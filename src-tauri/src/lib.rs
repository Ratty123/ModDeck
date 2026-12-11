pub mod ai;
pub mod auth;
pub mod commands;
pub mod db;
pub mod error;
pub mod nexus;
pub mod posts;
pub mod services;

use std::path::PathBuf;
use std::sync::Arc;

use secrecy::{ExposeSecret, SecretString};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};
use tokio::sync::{Mutex, RwLock};

use crate::ai::mcp::{
    run_stdio_server, start_http_server, McpActivityEvent, McpHttpRuntime, McpServerState,
};
use crate::ai::tools::ToolContext;
use crate::auth::api_key::ApiKeyProvider;
use crate::auth::keyring_store::{OsKeyringStore, KEYRING_MCP_TOKEN_ACCOUNT};
use crate::auth::{AuthProvider, ValidatedUser};
use crate::db::Database;
use crate::nexus::NexusClient;
use crate::posts::{BrowserPostsProvider, PostsProvider};
use crate::services::poller::{spawn_background_poller, sync_mods_and_snapshots};

pub struct AppState {
    pub db: Arc<Database>,
    pub upload_lock: Mutex<()>,
    pub upload_cancel: tokio::sync::watch::Sender<()>,
    pub api_key_provider: Arc<ApiKeyProvider>,
    pub nexus: Arc<NexusClient>,
    pub posts: Arc<dyn PostsProvider>,
    pub current_user: Arc<RwLock<Option<ValidatedUser>>>,
    pub mcp_runtime: McpServerState,
    pub mcp_token: Arc<RwLock<String>>,
}

impl AppState {
    pub fn tool_context(&self) -> ToolContext {
        ToolContext {
            db: self.db.clone(),
            nexus: self.nexus.clone(),
            current_user: self.current_user.clone(),
        }
    }

    pub fn is_mcp_running_from_guard(&self, guard: &McpHttpRuntime) -> bool {
        guard.is_running()
    }

    pub fn recent_mcp_from_guard(&self, guard: &McpHttpRuntime) -> Vec<McpActivityEvent> {
        guard.recent()
    }
}

fn load_or_create_mcp_token() -> String {
    if let Ok(Some(secret)) = OsKeyringStore.load_named_secret(KEYRING_MCP_TOKEN_ACCOUNT) {
        let val = secret.expose_secret().trim().to_string();
        if !val.is_empty() {
            return val;
        }
    }
    let generated = uuid::Uuid::new_v4().to_string();
    let _ = OsKeyringStore.save_named_secret(
        KEYRING_MCP_TOKEN_ACCOUNT,
        &SecretString::from(generated.clone()),
    );
    generated
}

fn resolve_default_db_path() -> PathBuf {
    let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("app.moddeck.desktop").join("moddeck.sqlite3")
}

/// Runs the standalone stdio MCP server (`moddeck.exe --mcp`).
pub fn run_mcp_stdio() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    rt.block_on(async {
        let db_path = resolve_default_db_path();
        let db = Arc::new(Database::open(&db_path).expect("open sqlite database"));
        let api_key_provider = Arc::new(ApiKeyProvider::new_os());
        let _ = api_key_provider.load_if_present().await;
        let auth: Arc<dyn AuthProvider> = api_key_provider;
        let nexus = Arc::new(NexusClient::new(auth).expect("nexus client"));
        let ctx = ToolContext {
            db,
            nexus,
            current_user: Arc::new(RwLock::new(None)),
        };
        if let Err(err) = run_stdio_server(ctx).await {
            eprintln!("ModDeck MCP stdio error: {err}");
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            let db_path = data_dir.join("moddeck.sqlite3");
            let db = Arc::new(Database::open(&db_path).map_err(std::io::Error::other)?);

            let api_key_provider = Arc::new(ApiKeyProvider::new_os());
            let auth: Arc<dyn AuthProvider> = api_key_provider.clone();
            let nexus = Arc::new(NexusClient::new(auth.clone()).map_err(std::io::Error::other)?);
            let posts: Arc<dyn PostsProvider> = Arc::new(BrowserPostsProvider);
            let current_user = Arc::new(RwLock::new(None));
            let mcp_runtime = Arc::new(Mutex::new(McpHttpRuntime::default()));
            let mcp_token = Arc::new(RwLock::new(load_or_create_mcp_token()));

            let app_state = AppState {
                upload_lock: Mutex::new(()),
                upload_cancel: tokio::sync::watch::channel(()).0,
                db: db.clone(),
                api_key_provider: api_key_provider.clone(),
                nexus: nexus.clone(),
                posts,
                current_user: current_user.clone(),
                mcp_runtime: mcp_runtime.clone(),
                mcp_token: mcp_token.clone(),
            };
            let initial_settings = db.get_settings().unwrap_or_default();
            let tool_ctx = app_state.tool_context();
            app.manage(app_state);

            if initial_settings.mcp_http_enabled {
                let app_c = app.handle().clone();
                let port = initial_settings.mcp_http_port;
                tauri::async_runtime::spawn(async move {
                    let cb: Arc<dyn Fn(McpActivityEvent) + Send + Sync> = Arc::new(move |ev| {
                        let _ = app_c.emit("mcp-activity", &ev);
                    });
                    if let Err(e) =
                        start_http_server(mcp_runtime, tool_ctx, port, mcp_token, Some(cb)).await
                    {
                        tracing::warn!("Could not auto-start MCP HTTP server: {e}");
                    }
                });
            }

            setup_tray(
                app,
                db.clone(),
                nexus.clone(),
                auth.clone(),
                current_user.clone(),
            )?;
            spawn_background_poller(app.handle().clone(), db, nexus, auth, current_user);

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<AppState>();
                    let minimize = state
                        .db
                        .get_settings()
                        .map(|s| s.minimize_to_tray)
                        .unwrap_or(false);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::auth::sign_in_with_api_key,
            commands::auth::try_restore_session,
            commands::auth::get_auth_status,
            commands::auth::sign_out,
            commands::dashboard::sync_mods,
            commands::dashboard::get_dashboard_mods,
            commands::dashboard::update_mod_pref,
            commands::dashboard::open_mod_page,
            commands::stats::get_mod_stat_history,
            commands::stats::record_daily_snapshot,
            commands::stats::get_monthly_analytics,
            commands::stats::get_monthly_mod_breakdown,
            commands::stats::get_donation_points,
            commands::stats::get_mod_endorsers,
            commands::stats::export_stats_csv,
            commands::bugs::list_bugs,
            commands::bugs::get_bug_detail,
            commands::bugs::mark_bug_read,
            commands::bugs::update_bug,
            commands::bugs::reply_to_bug,
            commands::bugs::list_reply_templates,
            commands::bugs::save_reply_template,
            commands::bugs::delete_reply_template,
            commands::editor::load_mod_text,
            commands::editor::save_draft,
            commands::editor::discard_draft,
            commands::editor::publish_mod_text,
            commands::editor::list_publish_history,
            commands::editor::list_reusable_blocks,
            commands::editor::save_reusable_block,
            commands::editor::delete_reusable_block,
            commands::editor::read_markdown_file,
            commands::editor::save_text_file,
            commands::publish::list_mod_files,
            commands::publish::list_mod_file_versions,
            commands::publish::list_mod_changelogs,
            commands::publish::probe_archive,
            commands::publish::publish_release,
            commands::publish::list_upload_history,
            commands::posts::open_posts_panel,
            commands::posts::mark_comments_seen,
            commands::workspace::author_records,
            commands::workspace::save_author_record,
            commands::workspace::activity_feed,
            commands::workspace::update_activity,
            commands::workspace::report_dates,
            commands::workspace::workspace_backup,
            commands::project::inspect_archive,
            commands::project::git_log,
            commands::project::check_page_link,
            commands::publish::cancel_upload,
            commands::publish::publish_changelog,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::get_rate_limits,
            commands::settings::get_write_audit_log,
            commands::settings::check_for_updates,
            commands::ai::ai_detect_clis,
            commands::ai::ai_chat_send,
            commands::ai::ai_save_api_key,
            commands::ai::ai_clear_api_key,
            commands::ai::ai_has_api_key,
            commands::ai::mcp_get_status,
            commands::ai::mcp_set_enabled,
            commands::ai::mcp_get_token,
            commands::ai::mcp_regenerate_token,
            commands::ai::list_pending_ai_actions,
            commands::ai::approve_pending_ai_action,
            commands::ai::reject_pending_ai_action,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ModDeck");
}

fn setup_tray(
    app: &tauri::App,
    db: Arc<Database>,
    nexus: Arc<NexusClient>,
    auth: Arc<dyn AuthProvider>,
    current_user: Arc<RwLock<Option<ValidatedUser>>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let show_item = MenuItem::with_id(app, "show", "Show ModDeck", true, None::<&str>)?;
    let sync_item = MenuItem::with_id(app, "sync", "Sync Now", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &sync_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("moddeck-tray")
        .menu(&menu)
        .tooltip("ModDeck");
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .on_menu_event(move |app_handle, event| match event.id().as_ref() {
            "show" => {
                if let Some(win) = app_handle.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
            "sync" => {
                let db_c = db.clone();
                let nexus_c = nexus.clone();
                let auth_c = auth.clone();
                let user_c = current_user.clone();
                let app_c = app_handle.clone();
                tauri::async_runtime::spawn(async move {
                    if !auth_c.is_configured().await {
                        return;
                    }
                    let u = user_c.read().await.clone();
                    if let Ok(payload) = sync_mods_and_snapshots(&nexus_c, &db_c, u.as_ref()).await
                    {
                        let _ = app_c.emit("mods-synced", &payload);
                    }
                });
            }
            "quit" => {
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(win) = tray.app_handle().get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}
