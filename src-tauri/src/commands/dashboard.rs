use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::db::mods_repo::DashboardMod;
use crate::error::AppError;
use crate::services::poller::{sync_mods_and_snapshots, SyncEventPayload};
use crate::AppState;

#[tauri::command]
pub async fn sync_mods(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncEventPayload, String> {
    let user = state.current_user.read().await.clone();
    let payload = sync_mods_and_snapshots(&state.nexus, &state.db, user.as_ref())
        .await
        .map_err(String::from)?;
    let _ = app.emit("mods-synced", &payload);
    Ok(payload)
}

#[tauri::command]
pub async fn get_dashboard_mods(state: State<'_, AppState>) -> Result<Vec<DashboardMod>, String> {
    state.db.get_dashboard_mods().map_err(String::from)
}

#[tauri::command]
pub async fn update_mod_pref(
    mod_id: String,
    pinned: Option<bool>,
    hidden: Option<bool>,
    sort_order: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<DashboardMod>, String> {
    state
        .db
        .update_mod_preference(&mod_id, pinned, hidden, sort_order)
        .map_err(String::from)?;
    state.db.get_dashboard_mods().map_err(String::from)
}

#[tauri::command]
pub async fn open_mod_page(
    app: AppHandle,
    game_domain: String,
    game_scoped_id: String,
    section: Option<String>,
) -> Result<(), String> {
    if !game_domain
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || !game_scoped_id.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(String::from(AppError::ValidationFailed(
            "Invalid mod domain or ID.".into(),
        )));
    }
    let url = match section.as_deref() {
        Some("edit") => {
            format!("https://www.nexusmods.com/{game_domain}/mods/edit/?id={game_scoped_id}")
        }
        Some("permissions") => {
            format!("https://www.nexusmods.com/{game_domain}/mods/{game_scoped_id}?tab=description")
        }
        _ => format!("https://www.nexusmods.com/{game_domain}/mods/{game_scoped_id}"),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| String::from(AppError::Internal(e.to_string())))
}
