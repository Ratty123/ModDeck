use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

use crate::db::audit_repo::{AppSettings, WriteAuditEntry};
use crate::nexus::rate_limit::RateLimitStatus;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub update_available: bool,
    pub latest_version: Option<String>,
    pub notes: Option<String>,
    pub message: String,
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings().map_err(String::from)
}

#[tauri::command]
pub async fn update_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    state.db.save_settings(&settings).map_err(String::from)
}

#[tauri::command]
pub async fn get_rate_limits(state: State<'_, AppState>) -> Result<RateLimitStatus, String> {
    Ok(state.nexus.rate_limit_status().await)
}

#[tauri::command]
pub async fn get_write_audit_log(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<WriteAuditEntry>, String> {
    state
        .db
        .list_write_audit_log(limit.unwrap_or(100))
        .map_err(String::from)
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let updater = match app.updater() {
        Ok(u) => u,
        Err(e) => {
            return Ok(UpdateCheckResult {
                current_version: current,
                update_available: false,
                latest_version: None,
                notes: None,
                message: format!("Updater not configured for this build: {e}"),
            });
        }
    };

    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateCheckResult {
            current_version: current,
            update_available: true,
            latest_version: Some(update.version.clone()),
            notes: update.body.clone(),
            message: format!("Version {} is available.", update.version),
        }),
        Ok(None) => Ok(UpdateCheckResult {
            current_version: current,
            update_available: false,
            latest_version: None,
            notes: None,
            message: "ModDeck is up to date.".to_string(),
        }),
        Err(e) => Ok(UpdateCheckResult {
            current_version: current,
            update_available: false,
            latest_version: None,
            notes: None,
            message: format!("Could not check for updates: {e}"),
        }),
    }
}
