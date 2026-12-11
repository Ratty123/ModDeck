use std::sync::Arc;

use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::ai::chat::{run_ai_chat, AiChatResponse, ChatTurn};
use crate::ai::cli::{detect_installed_clis, is_cli_provider, run_cli_chat, DetectedCli};
use crate::ai::mcp::{start_http_server, stop_http_server, McpActivityEvent};
use crate::ai::tools::approve_and_execute_pending_action;
use crate::auth::keyring_store::{OsKeyringStore, KEYRING_AI_ACCOUNT, KEYRING_MCP_TOKEN_ACCOUNT};
use crate::db::ai_repo::PendingAiAction;
use crate::error::AppError;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct McpStatus {
    pub http_enabled: bool,
    pub http_running: bool,
    pub http_port: u16,
    pub http_url: String,
    pub executable_path: String,
    pub stdio_config_json: String,
    pub http_config_json: String,
    pub claude_mcp_cmd: String,
    pub agy_mcp_cmd: String,
    pub codex_mcp_cmd: String,
    pub recent_activity: Vec<McpActivityEvent>,
}

#[tauri::command]
pub async fn ai_detect_clis() -> Result<Vec<DetectedCli>, String> {
    Ok(detect_installed_clis())
}

#[tauri::command]
pub async fn ai_chat_send(
    app: AppHandle,
    messages: Vec<ChatTurn>,
    draft_only: Option<bool>,
    state: State<'_, AppState>,
) -> Result<AiChatResponse, String> {
    let settings = state.db.get_settings().map_err(String::from)?;
    let ctx = state.tool_context();

    let res = if is_cli_provider(&settings.ai_provider) {
        run_cli_chat(
            &ctx,
            &settings.ai_provider,
            &settings.ai_cli_path,
            &settings.ai_model,
            messages,
            draft_only.unwrap_or(false),
        )
        .await
        .map_err(String::from)?
    } else {
        let api_key = OsKeyringStore
            .load_named_secret(KEYRING_AI_ACCOUNT)
            .ok()
            .flatten()
            .map(|s| s.expose_secret().to_string());

        run_ai_chat(
            &ctx,
            &settings.ai_base_url,
            &settings.ai_model,
            api_key,
            messages,
            draft_only.unwrap_or(false),
        )
        .await
        .map_err(String::from)?
    };

    if !res.pending_actions_created.is_empty() {
        let _ = app.emit("ai-action-pending", &res.pending_actions_created);
    }
    Ok(res)
}

#[tauri::command]
pub async fn ai_save_api_key(api_key: String) -> Result<(), String> {
    let trimmed = api_key.trim().to_string();
    if trimmed.is_empty() {
        return Err(String::from(AppError::ValidationFailed(
            "AI API key cannot be empty.".into(),
        )));
    }
    let secret = SecretString::from(trimmed);
    OsKeyringStore
        .save_named_secret(KEYRING_AI_ACCOUNT, &secret)
        .map_err(String::from)
}

#[tauri::command]
pub async fn ai_clear_api_key() -> Result<(), String> {
    OsKeyringStore
        .delete_named_secret(KEYRING_AI_ACCOUNT)
        .map_err(String::from)
}

#[tauri::command]
pub async fn ai_has_api_key() -> Result<bool, String> {
    Ok(OsKeyringStore
        .load_named_secret(KEYRING_AI_ACCOUNT)
        .map_err(String::from)?
        .is_some())
}

#[tauri::command]
pub async fn mcp_get_status(state: State<'_, AppState>) -> Result<McpStatus, String> {
    let settings = state.db.get_settings().map_err(String::from)?;
    let guard = state.mcp_runtime.lock().await;
    let exe_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "moddeck.exe".to_string());
    let token = state.mcp_token.read().await.clone();

    let port = settings.mcp_http_port;
    let http_url = format!("http://127.0.0.1:{port}/mcp");

    let stdio_config_json = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "moddeck": {
                "command": exe_path,
                "args": ["--mcp"]
            }
        }
    }))
    .unwrap_or_default();

    let http_config_json = serde_json::to_string_pretty(&serde_json::json!({
        "mcpServers": {
            "moddeck": {
                "url": http_url,
                "headers": {
                    "Authorization": format!("Bearer {token}")
                }
            }
        }
    }))
    .unwrap_or_default();

    let claude_mcp_cmd = format!("claude mcp add moddeck -- \"{exe_path}\" --mcp");
    let agy_mcp_cmd = format!("agy mcp add moddeck -- \"{exe_path}\" --mcp");
    let codex_mcp_cmd = format!("codex mcp add moddeck -- \"{exe_path}\" --mcp");

    Ok(McpStatus {
        http_enabled: settings.mcp_http_enabled,
        http_running: state.is_mcp_running_from_guard(&guard),
        http_port: port,
        http_url,
        executable_path: exe_path,
        stdio_config_json,
        http_config_json,
        claude_mcp_cmd,
        agy_mcp_cmd,
        codex_mcp_cmd,
        recent_activity: state.recent_mcp_from_guard(&guard),
    })
}

#[tauri::command]
pub async fn mcp_set_enabled(
    app: AppHandle,
    enabled: bool,
    port: u16,
    state: State<'_, AppState>,
) -> Result<McpStatus, String> {
    let mut settings = state.db.get_settings().map_err(String::from)?;
    settings.mcp_http_enabled = enabled;
    settings.mcp_http_port = port.clamp(1024, 65535);
    let saved = state.db.save_settings(&settings).map_err(String::from)?;

    if saved.mcp_http_enabled {
        let app_c = app.clone();
        let cb: Arc<dyn Fn(McpActivityEvent) + Send + Sync> = Arc::new(move |ev| {
            let _ = app_c.emit("mcp-activity", &ev);
        });
        start_http_server(
            state.mcp_runtime.clone(),
            state.tool_context(),
            saved.mcp_http_port,
            state.mcp_token.clone(),
            Some(cb),
        )
        .await?;
    } else {
        stop_http_server(state.mcp_runtime.clone()).await;
    }

    mcp_get_status(state).await
}

#[tauri::command]
pub async fn mcp_get_token(state: State<'_, AppState>) -> Result<String, String> {
    Ok(state.mcp_token.read().await.clone())
}

#[tauri::command]
pub async fn mcp_regenerate_token(state: State<'_, AppState>) -> Result<String, String> {
    let new_token = uuid::Uuid::new_v4().to_string();
    let secret = SecretString::from(new_token.clone());
    OsKeyringStore
        .save_named_secret(KEYRING_MCP_TOKEN_ACCOUNT, &secret)
        .map_err(String::from)?;
    let mut guard = state.mcp_token.write().await;
    *guard = new_token.clone();
    Ok(new_token)
}

#[tauri::command]
pub async fn list_pending_ai_actions(
    status: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<PendingAiAction>, String> {
    state
        .db
        .list_pending_ai_actions(status.as_deref())
        .map_err(String::from)
}

#[tauri::command]
pub async fn approve_pending_ai_action(
    id: i64,
    state: State<'_, AppState>,
) -> Result<PendingAiAction, String> {
    approve_and_execute_pending_action(&state.db, &state.nexus, id)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn reject_pending_ai_action(
    id: i64,
    state: State<'_, AppState>,
) -> Result<PendingAiAction, String> {
    state
        .db
        .resolve_pending_ai_action(id, "rejected", "Rejected by author")
        .map_err(String::from)
}
