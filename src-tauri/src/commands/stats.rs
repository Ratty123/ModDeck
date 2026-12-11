use tauri::State;

use crate::db::stats_repo::StatSnapshot;
use crate::error::AppError;
use crate::nexus::models::{
    DonationPointsEntry, ModEndorsersPage, MonthlyAnalyticsData, MonthlyModBreakdown,
};
use crate::AppState;

#[tauri::command]
pub async fn get_mod_stat_history(
    mod_id: Option<String>,
    days: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<StatSnapshot>, String> {
    state
        .db
        .get_stat_history(mod_id.as_deref(), days)
        .map_err(String::from)
}

#[tauri::command]
pub async fn record_daily_snapshot(state: State<'_, AppState>) -> Result<(), String> {
    let team_mods = state.nexus.get_team_mods().await.map_err(String::from)?;
    state
        .db
        .record_daily_snapshots(&team_mods)
        .map_err(String::from)
}

#[tauri::command]
pub async fn get_monthly_analytics(
    page: Option<u32>,
    page_size: Option<u32>,
    state: State<'_, AppState>,
) -> Result<MonthlyAnalyticsData, String> {
    let user_id = require_user_id(&state).await.map_err(String::from)?;
    state
        .nexus
        .get_monthly_analytics(user_id, page.unwrap_or(1), page_size.unwrap_or(24))
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn get_monthly_mod_breakdown(
    year: i32,
    month: i32,
    state: State<'_, AppState>,
) -> Result<MonthlyModBreakdown, String> {
    let user_id = require_user_id(&state).await.map_err(String::from)?;
    state
        .nexus
        .get_monthly_mod_breakdown(user_id, year, month)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn get_donation_points(
    state: State<'_, AppState>,
) -> Result<Vec<DonationPointsEntry>, String> {
    let user_id = require_user_id(&state).await.map_err(String::from)?;
    state
        .nexus
        .get_donation_points_summary(user_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn get_mod_endorsers(
    mod_uid: String,
    first: Option<u32>,
    after: Option<String>,
    state: State<'_, AppState>,
) -> Result<ModEndorsersPage, String> {
    state
        .nexus
        .get_mod_endorsers(&mod_uid, first.unwrap_or(50), after)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn export_stats_csv(
    mod_id: Option<String>,
    target_path: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let csv = state
        .db
        .build_stats_csv(mod_id.as_deref())
        .map_err(String::from)?;
    std::fs::write(&target_path, csv)
        .map_err(|e| String::from(AppError::Internal(format!("Failed writing CSV: {e}"))))?;
    Ok(target_path)
}

async fn require_user_id(state: &State<'_, AppState>) -> Result<u64, AppError> {
    let guard = state.current_user.read().await;
    guard
        .as_ref()
        .map(|u| u.user_id)
        .ok_or(AppError::AuthRequired)
}
