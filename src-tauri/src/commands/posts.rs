use tauri::{AppHandle, State};

use crate::db::mods_repo::DashboardMod;
use crate::AppState;

#[tauri::command]
pub async fn open_posts_panel(
    app: AppHandle,
    mod_id: String,
    game_domain: String,
    game_scoped_id: String,
    mod_name: String,
    state: State<'_, AppState>,
) -> Result<Vec<DashboardMod>, String> {
    state
        .posts
        .open_mod_posts(&app, &game_domain, &game_scoped_id, &mod_name)
        .map_err(String::from)?;
    let owner = super::workspace::author(&state).await?;
    state.db.mark_comments_seen(&mod_id)?;
    state.db.seen_activity(owner, &mod_id, None)?;
    state.db.get_dashboard_mods().map_err(String::from)
}

#[tauri::command]
pub async fn mark_comments_seen(
    mod_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<DashboardMod>, String> {
    let owner = super::workspace::author(&state).await?;
    state.db.mark_comments_seen(&mod_id)?;
    state.db.seen_activity(owner, &mod_id, None)?;
    state.db.get_dashboard_mods().map_err(String::from)
}
