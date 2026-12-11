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
    let alerts = db.upsert_team_mods(&team_mods)?;
    db.record_daily_snapshots(&team_mods)?;

    if let Some(user) = current_user {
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
                    if latest_settings.desktop_notifications
                        && !payload.new_comment_alerts.is_empty()
                    {
                        let total_new: u64 = payload
                            .new_comment_alerts
                            .iter()
                            .map(|a| a.new_comments)
                            .sum();
                        let summary_text = if payload.new_comment_alerts.len() == 1 {
                            let first = &payload.new_comment_alerts[0];
                            format!(
                                "{} has {} new comment(s).",
                                first.mod_name, first.new_comments
                            )
                        } else {
                            format!(
                                "{total_new} new comment(s) across {} mods.",
                                payload.new_comment_alerts.len()
                            )
                        };
                        let _ = app
                            .notification()
                            .builder()
                            .title("ModDeck: New Nexus comments")
                            .body(summary_text)
                            .show();
                    }
                    let _ = app.emit("mods-synced", &payload);
                }
                Err(err) => {
                    tracing::warn!("Background poll skipped due to error: {err}");
                }
            }
        }
    });
}
