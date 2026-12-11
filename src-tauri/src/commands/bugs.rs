use serde::Serialize;
use tauri::State;

use crate::db::audit_repo::NewWriteAudit;
use crate::db::bugs_repo::ReplyTemplate;
use crate::nexus::models::{ModBug, ModBugReply, ModBugWithReplies, PaginationMeta, PatchField};
use crate::nexus::v3_bugs::BugListQuery;
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct BugInboxItem {
    #[serde(flatten)]
    pub bug: ModBug,
    pub is_unread: bool,
    pub reply_text: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BugInboxResponse {
    pub bugs: Vec<BugInboxItem>,
    pub meta: PaginationMeta,
}

#[tauri::command]
pub async fn list_bugs(
    query: BugListQuery,
    unread_only: Option<bool>,
    search_replies: Option<bool>,
    state: State<'_, AppState>,
) -> Result<BugInboxResponse, String> {
    let owner = super::workspace::author(&state).await?;
    let complete = query.mod_id.is_none()
        && query.status.is_none()
        && query.priority.is_none()
        && query.state.is_none();
    let all = state.nexus.bug_pages(query, None).await?;
    state.db.index_bugs(owner, &all, complete)?;
    let read_states = state.db.get_bug_read_states().map_err(String::from)?;

    let mut items: Vec<BugInboxItem> = all
        .into_iter()
        .map(|bug| {
            let is_unread = match read_states.get(&bug.id) {
                None => true,
                Some(seen) => {
                    bug.last_activity_at != seen.last_seen_activity_at
                        || bug.reply_count > seen.seen_reply_count
                }
            };
            BugInboxItem {
                bug,
                is_unread,
                reply_text: None,
            }
        })
        .collect();

    if unread_only.unwrap_or(false) {
        items.retain(|b| b.is_unread);
    }

    if search_replies.unwrap_or(false) {
        for item in &mut items {
            if item.bug.reply_count == 0 {
                continue;
            }
            let replies = if let Some(cached) = state.db.cached_replies(owner, &item.bug)? {
                cached
            } else {
                let status = state.nexus.rate_limit_status().await;
                if status.hourly_remaining.is_some_and(|n| n < 10)
                    || status.daily_remaining.is_some_and(|n| n < 10)
                {
                    return Err("Reply indexing paused near the API limit. Cached threads are retained. Try again after reset.".into());
                }
                let detail = state.nexus.get_mod_bug(&item.bug.id).await?;
                state
                    .db
                    .cache_replies(owner, &detail.bug, &detail.replies)?;
                detail.replies
            };
            item.reply_text = Some(
                replies
                    .into_iter()
                    .map(|r| format!("{} {}", r.author.name, r.content))
                    .collect::<Vec<_>>()
                    .join("\n"),
            );
        }
    }
    let count = items.len();
    Ok(BugInboxResponse {
        bugs: items,
        meta: PaginationMeta {
            page: 1,
            page_size: count as u32,
            total_count: count as u64,
        },
    })
}

#[tauri::command]
pub async fn get_bug_detail(
    bug_id: String,
    state: State<'_, AppState>,
) -> Result<ModBugWithReplies, String> {
    let detail = state
        .nexus
        .get_mod_bug(&bug_id)
        .await
        .map_err(String::from)?;
    let owner = super::workspace::author(&state).await?;
    state
        .db
        .index_bugs(owner, std::slice::from_ref(&detail.bug), false)?;
    state
        .db
        .cache_replies(owner, &detail.bug, &detail.replies)?;
    state
        .db
        .seen_activity(owner, &detail.bug.mod_info.id, Some(&detail.bug.id))?;
    let _ = state.db.mark_bug_read(
        &detail.bug.id,
        &detail.bug.last_activity_at,
        detail.bug.reply_count,
    );
    Ok(detail)
}

#[tauri::command]
pub async fn mark_bug_read(
    bug_id: String,
    last_activity_at: String,
    reply_count: u64,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .db
        .mark_bug_read(&bug_id, &last_activity_at, reply_count)
        .map_err(String::from)
}

#[tauri::command]
pub async fn update_bug(
    bug_id: String,
    mod_id: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    fixed_version: Option<String>,
    clear_fixed_version: bool,
    state: State<'_, AppState>,
) -> Result<ModBug, String> {
    let fv_patch = if clear_fixed_version {
        PatchField::Null
    } else if let Some(v) = fixed_version {
        if v.trim().is_empty() {
            PatchField::Null
        } else {
            PatchField::Value(v.trim().to_string())
        }
    } else {
        PatchField::Absent
    };

    let res = state
        .nexus
        .update_mod_bug(&bug_id, status.clone(), priority.clone(), fv_patch)
        .await;

    let summary = format!(
        "Update bug #{bug_id}: status={}, priority={}, clear_fixed_version={}",
        status.as_deref().unwrap_or("(unchanged)"),
        priority.as_deref().unwrap_or("(unchanged)"),
        clear_fixed_version
    );
    let _ = state.db.record_write_audit(NewWriteAudit {
        method: "PATCH",
        endpoint: &format!("/v3/mod-bugs/{bug_id}"),
        mod_id: mod_id.as_deref(),
        summary: &summary,
        status_code: None,
        success: res.is_ok(),
        result_message: &match &res {
            Ok(_) => "Bug updated".to_string(),
            Err(e) => e.to_string(),
        },
    });

    res.map_err(String::from)
}

#[tauri::command]
pub async fn reply_to_bug(
    bug_id: String,
    mod_id: Option<String>,
    content: String,
    state: State<'_, AppState>,
) -> Result<ModBugReply, String> {
    let res = state.nexus.reply_to_mod_bug(&bug_id, content).await;
    let _ = state.db.record_write_audit(NewWriteAudit {
        method: "POST",
        endpoint: &format!("/v3/mod-bugs/{bug_id}/replies"),
        mod_id: mod_id.as_deref(),
        summary: &format!("Post reply to bug #{bug_id}"),
        status_code: None,
        success: res.is_ok(),
        result_message: &match &res {
            Ok(r) => format!("Reply {} posted", r.id),
            Err(e) => e.to_string(),
        },
    });
    res.map_err(String::from)
}

#[tauri::command]
pub async fn list_reply_templates(
    state: State<'_, AppState>,
) -> Result<Vec<ReplyTemplate>, String> {
    state.db.list_reply_templates().map_err(String::from)
}

#[tauri::command]
pub async fn save_reply_template(
    id: Option<i64>,
    title: String,
    body: String,
    state: State<'_, AppState>,
) -> Result<ReplyTemplate, String> {
    state
        .db
        .save_reply_template(id, &title, &body)
        .map_err(String::from)
}

#[tauri::command]
pub async fn delete_reply_template(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    state.db.delete_reply_template(id).map_err(String::from)
}
