use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;
use tokio::time::sleep;

use crate::auth::{AuthProvider, ValidatedUser};
use crate::db::mods_repo::{CommentAlert, DashboardMod};
use crate::db::Database;
use crate::error::AppError;
use crate::nexus::NexusClient;

#[derive(Debug, Clone, Serialize)]
pub struct SyncEventPayload {
    pub mods: Vec<DashboardMod>,
    pub new_comment_alerts: Vec<CommentAlert>,
}

pub async fn sync_mods_and_snapshots(
    nexus: &NexusClient,
    db: &Database,
    current_user: Option<&ValidatedUser>,
) -> Result<SyncEventPayload, AppError> {
    let team_mods = nexus.get_team_mods().await?;
    let alerts = db.sync_portfolio(current_user.map_or(0, |u| u.user_id), &team_mods)?;
    db.record_daily_snapshots(&team_mods)?;

    if let Some(user) = current_user {
        if team_mods.iter().any(|m| m.bug_tracker_enabled()) {
            let since = db.bug_watermark(user.user_id)?;
            let query = crate::nexus::v3_bugs::BugListQuery {
                sort: Some("last_activity".into()),
                ..Default::default()
            };
            match nexus.bug_pages(query, since.as_deref()).await {
                Ok(bugs) => db.index_bugs(user.user_id, &bugs, true)?,
                Err(err) => tracing::warn!("Bug activity sync deferred: {err}"),
            }
        }
        if let Ok(summaries) = nexus.get_uploader_mod_summaries(user.user_id).await {
            for item in summaries {
                let _ = db.update_mod_summary_and_version(
                    &item.uid,
                    item.summary.as_deref(),
                    item.version.as_deref(),
                );
            }
        }
    }

    let mods = db.get_dashboard_mods()?;
    Ok(SyncEventPayload {
        mods,
        new_comment_alerts: alerts,
    })
}

pub fn spawn_background_poller(
    app: AppHandle,
    db: Arc<Database>,
    nexus: Arc<NexusClient>,
    auth: Arc<dyn AuthProvider>,
    user_state: Arc<tokio::sync::RwLock<Option<ValidatedUser>>>,
) {
    let timer_app = app.clone();
    let timer_db = db.clone();
    let timer_user = user_state.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if let Some(user) = timer_user.read().await.clone() {
                if timer_db.due_reminders(user.user_id).unwrap_or_default() > 0 {
                    let _ = timer_app.emit("activity-changed", ());
                }
                let enabled = timer_db
                    .get_settings()
                    .is_ok_and(|s| s.desktop_notifications);
                if let Ok(Some(message)) =
                    timer_db.notifications(user.user_id, enabled, chrono::Local::now())
                {
                    let _ = timer_app
                        .notification()
                        .builder()
                        .title("ModDeck")
                        .body(message)
                        .show();
                }
            }
            sleep(Duration::from_secs(30)).await;
        }
    });
    tauri::async_runtime::spawn(async move {
        loop {
            let settings = db.get_settings().unwrap_or_default();
            let interval_mins = settings.polling_interval_minutes.clamp(5, 1440);
            sleep(Duration::from_secs(interval_mins * 60)).await;

            let latest_settings = db.get_settings().unwrap_or_default();
            if !latest_settings.polling_enabled || !auth.is_configured().await {
                continue;
            }

            let user_opt = user_state.read().await.clone();
            match sync_mods_and_snapshots(&nexus, &db, user_opt.as_ref()).await {
                Ok(payload) => {
                    let _ = app.emit("mods-synced", &payload);
                }
                Err(err) => {
                    tracing::warn!("Background poll skipped due to error: {err}");
                }
            }
        }
    });
}
