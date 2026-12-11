use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::auth::ValidatedUser;
use crate::db::ai_repo::{NewPendingAiAction, PendingAiAction};
use crate::db::audit_repo::NewWriteAudit;
use crate::db::Database;
use crate::error::AppError;
use crate::nexus::models::PatchField;
use crate::nexus::v3_bugs::BugListQuery;
use crate::nexus::NexusClient;
use crate::services::poller::sync_mods_and_snapshots;

#[derive(Debug, Clone, Serialize)]
pub struct ToolDefinition {
    pub name: &'static str,
    pub description: &'static str,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

#[derive(Clone)]
pub struct ToolContext {
    pub db: Arc<Database>,
    pub nexus: Arc<NexusClient>,
    pub current_user: Arc<tokio::sync::RwLock<Option<ValidatedUser>>>,
}

pub fn all_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name:"list_file_versions",description:"Read file version history and upload dates for a Nexus file.",
            input_schema:json!({"type":"object","required":["file_id"],"properties":{"file_id":{"type":"string"}}}),
        },
        ToolDefinition {
            name:"weekly_activity",description:"Read recent portfolio activity for weekly summaries, excluding private reminders.",
            input_schema:json!({"type":"object","properties":{}}),
        },
        ToolDefinition {
            name: "list_mods",
            description: "List cached mods from ModDeck's local database with stats, open bug counts, and unread comment counts.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "include_hidden": { "type": "boolean", "description": "Include hidden mods (default true)" }
                }
            }),
        },
        ToolDefinition {
            name: "sync_mods",
            description: "Sync all owned and team mods from Nexus Mods (/v3/team-mods), update daily snapshots, and return any new comment alerts.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDefinition {
            name: "get_mod_details",
            description: "Fetch full details and BBCode description for one mod from Nexus Mods plus any local draft.",
            input_schema: json!({
                "type": "object",
                "required": ["mod_id"],
                "properties": {
                    "mod_id": { "type": "string", "description": "Global v3 mod ID" }
                }
            }),
        },
        ToolDefinition {
            name: "get_mod_stats_history",
            description: "Read daily SQLite stat snapshots (downloads, unique downloads, endorsements, comments, open bugs).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mod_id": { "type": "string", "description": "Optional global v3 mod ID; omit for aggregate across all mods" },
                    "days": { "type": "integer", "description": "Optional trailing day window (e.g. 7, 30, 90)" }
                }
            }),
        },
        ToolDefinition {
            name: "get_monthly_analytics",
            description: "Fetch monthly download analytics and Donation Points opt-in status from Nexus GraphQL.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "page": { "type": "integer", "minimum": 1 },
                    "page_size": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }),
        },
        ToolDefinition {
            name: "list_bugs",
            description: "List bug reports across your mods from Nexus Mods with optional filters.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mod_id": { "type": "string" },
                    "state": { "type": "string", "enum": ["open", "closed"] },
                    "status": { "type": "string" },
                    "priority": { "type": "string", "enum": ["not_set", "low", "medium", "high"] },
                    "page_size": { "type": "integer", "minimum": 1, "maximum": 100 }
                }
            }),
        },
        ToolDefinition {
            name: "get_bug_detail",
            description: "Fetch one bug report and its full reply thread from Nexus Mods.",
            input_schema: json!({
                "type": "object",
                "required": ["bug_id"],
                "properties": {
                    "bug_id": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "list_mod_files",
            description: "List all mod files and version counts for a mod.",
            input_schema: json!({
                "type": "object",
                "required": ["mod_id"],
                "properties": {
                    "mod_id": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "list_mod_changelogs",
            description: "List changelog entries for all versions of a mod.",
            input_schema: json!({
                "type": "object",
                "required": ["mod_id"],
                "properties": {
                    "mod_id": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "list_reusable_blocks",
            description: "List locally saved reusable BBCode blocks.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDefinition {
            name: "list_reply_templates",
            description: "List locally saved bug reply BBCode templates.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDefinition {
            name: "get_rate_limits",
            description: "Check remaining Nexus API hourly and daily quota.",
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolDefinition {
            name: "save_mod_draft",
            description: "Save a local description/summary draft in ModDeck's SQLite database (does not write to Nexus).",
            input_schema: json!({
                "type": "object",
                "required": ["mod_id"],
                "properties": {
                    "mod_id": { "type": "string" },
                    "summary": { "type": "string" },
                    "description": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "save_reply_template",
            description: "Save a reusable BBCode bug reply template locally in SQLite.",
            input_schema: json!({
                "type": "object",
                "required": ["title", "body"],
                "properties": {
                    "title": { "type": "string" },
                    "body": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "save_reusable_block",
            description: "Save a reusable BBCode block locally in SQLite.",
            input_schema: json!({
                "type": "object",
                "required": ["slug", "title", "content"],
                "properties": {
                    "slug": { "type": "string" },
                    "title": { "type": "string" },
                    "content": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "propose_mod_text_update",
            description: "Queue a proposed summary/description update (PATCH /v3/mods/{id}) for explicit author confirmation in ModDeck before anything is sent to Nexus.",
            input_schema: json!({
                "type": "object",
                "required": ["mod_id", "reason"],
                "properties": {
                    "mod_id": { "type": "string" },
                    "summary": { "type": "string" },
                    "description": { "type": "string" },
                    "reason": { "type": "string", "description": "Short explanation of why this change is proposed" }
                }
            }),
        },
        ToolDefinition {
            name: "propose_bug_triage",
            description: "Queue a proposed bug triage update (PATCH /v3/mod-bugs/{id}) for explicit author confirmation in ModDeck.",
            input_schema: json!({
                "type": "object",
                "required": ["bug_id", "reason"],
                "properties": {
                    "bug_id": { "type": "string" },
                    "mod_id": { "type": "string" },
                    "status": {
                        "type": "string",
                        "enum": ["new", "known_issue", "investigating", "needs_more_info", "fixed", "duplicate", "not_a_bug", "wont_fix"]
                    },
                    "priority": { "type": "string", "enum": ["not_set", "low", "medium", "high"] },
                    "fixed_version": { "type": "string" },
                    "clear_fixed_version": { "type": "boolean" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "propose_bug_reply",
            description: "Queue a proposed public BBCode reply to a bug report (POST /v3/mod-bugs/{id}/replies) for explicit author confirmation in ModDeck.",
            input_schema: json!({
                "type": "object",
                "required": ["bug_id", "content", "reason"],
                "properties": {
                    "bug_id": { "type": "string" },
                    "mod_id": { "type": "string" },
                    "content": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolDefinition {
            name: "propose_changelog_entry",
            description: "Queue a proposed additive changelog entry (POST /v3/mods/{id}/changelogs) for explicit author confirmation in ModDeck.",
            input_schema: json!({
                "type": "object",
                "required": ["mod_id", "version", "changelog", "reason"],
                "properties": {
                    "mod_id": { "type": "string" },
                    "version": { "type": "string" },
                    "changelog": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
    ]
}

pub async fn execute_tool(
    ctx: &ToolContext,
    source: &str,
    name: &str,
    args: Value,
) -> Result<Value, AppError> {
    match name {
        "list_file_versions" => Ok(json!(
            ctx.nexus
                .get_mod_file_versions(&req_str(&args, "file_id")?)
                .await?
        )),
        "weekly_activity" => {
            let owner = ensure_user(ctx).await?.user_id;
            let since = (chrono::Utc::now() - chrono::Duration::days(7)).to_rfc3339();
            Ok(json!(ctx
                .db
                .events(owner)?
                .into_iter()
                .filter(|e| e.created_at >= since && e.kind != "reminder")
                .take(200)
                .collect::<Vec<_>>()))
        }
        "list_mods" => {
            let include_hidden = args
                .get("include_hidden")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let mut mods = ctx.db.get_dashboard_mods()?;
            if !include_hidden {
                mods.retain(|m| !m.hidden);
            }
            Ok(serde_json::to_value(mods).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "sync_mods" => {
            let user = ensure_user(ctx).await.ok();
            let payload = sync_mods_and_snapshots(&ctx.nexus, &ctx.db, user.as_ref()).await?;
            Ok(json!({
                "mod_count": payload.mods.len(),
                "new_comment_alerts": payload.new_comment_alerts,
            }))
        }
        "get_mod_details" => {
            let mod_id = req_str(&args, "mod_id")?;
            let details = ctx.nexus.get_mod_details(&mod_id).await?;
            let draft = ctx.db.get_draft(&mod_id)?;
            Ok(json!({ "details": details, "local_draft": draft }))
        }
        "get_mod_stats_history" => {
            let mod_id = opt_str(&args, "mod_id");
            let days = args.get("days").and_then(|v| v.as_u64()).map(|d| d as u32);
            let rows = ctx.db.get_stat_history(mod_id.as_deref(), days)?;
            Ok(serde_json::to_value(rows).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "get_monthly_analytics" => {
            let user = ensure_user(ctx).await?;
            let page = args.get("page").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let page_size = args.get("page_size").and_then(|v| v.as_u64()).unwrap_or(24) as u32;
            let res = ctx
                .nexus
                .get_monthly_analytics(user.user_id, page, page_size)
                .await?;
            Ok(serde_json::to_value(res).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "list_bugs" => {
            let query = BugListQuery {
                mod_id: opt_str(&args, "mod_id"),
                state: opt_str(&args, "state"),
                status: opt_str(&args, "status"),
                priority: opt_str(&args, "priority"),
                sort: Some("last_activity".to_string()),
                after_id: None,
                page: Some(1),
                page_size: Some(
                    args.get("page_size")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(30)
                        .min(100) as u32,
                ),
            };
            let res = ctx.nexus.list_mod_bugs(&query).await?;
            Ok(serde_json::to_value(res).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "get_bug_detail" => {
            let bug_id = req_str(&args, "bug_id")?;
            let res = ctx.nexus.get_mod_bug(&bug_id).await?;
            Ok(serde_json::to_value(res).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "list_mod_files" => {
            let mod_id = req_str(&args, "mod_id")?;
            let res = ctx.nexus.get_mod_files(&mod_id).await?;
            Ok(serde_json::to_value(res).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "list_mod_changelogs" => {
            let mod_id = req_str(&args, "mod_id")?;
            let res = ctx.nexus.get_mod_changelogs(&mod_id).await?;
            Ok(serde_json::to_value(res).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "list_reusable_blocks" => {
            let rows = ctx.db.list_reusable_blocks()?;
            Ok(serde_json::to_value(rows).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "list_reply_templates" => {
            let rows = ctx.db.list_reply_templates()?;
            Ok(serde_json::to_value(rows).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "get_rate_limits" => {
            let rl = ctx.nexus.rate_limit_status().await;
            Ok(serde_json::to_value(rl).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "save_mod_draft" => {
            let mod_id = req_str(&args, "mod_id")?;
            let summary = opt_str(&args, "summary");
            let description = opt_str(&args, "description");
            let draft = ctx
                .db
                .save_draft(&mod_id, summary.as_deref(), description.as_deref())?;
            Ok(serde_json::to_value(draft).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "save_reply_template" => {
            let title = req_str(&args, "title")?;
            let body = req_str(&args, "body")?;
            let tpl = ctx.db.save_reply_template(None, &title, &body)?;
            Ok(serde_json::to_value(tpl).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "save_reusable_block" => {
            let slug = req_str(&args, "slug")?;
            let title = req_str(&args, "title")?;
            let content = req_str(&args, "content")?;
            let block = ctx.db.save_reusable_block(None, &slug, &title, &content)?;
            Ok(serde_json::to_value(block).map_err(|e| AppError::Internal(e.to_string()))?)
        }
        "propose_mod_text_update" => {
            let mod_id = req_str(&args, "mod_id")?;
            let summary = opt_str(&args, "summary");
            let description = opt_str(&args, "description");
            let reason = req_str(&args, "reason")?;
            if summary.is_none() && description.is_none() {
                return Err(AppError::ValidationFailed(
                    "Provide summary and/or description.".into(),
                ));
            }
            let live = ctx.nexus.get_mod_details(&mod_id).await?;
            let payload_json = serde_json::to_string(&json!({
                "mod_id": mod_id,
                "expected":{"summary":live.summary.unwrap_or_default(),"description":live.description.unwrap_or_default()},
                "summary": summary,
                "description": description
            }))
            .map_err(|e| AppError::Internal(e.to_string()))?;
            let action = ctx.db.create_pending_ai_action(NewPendingAiAction {
                source,
                action_type: "mod_text_update",
                mod_id: Some(&mod_id),
                target_label: &format!("Mod #{mod_id} text"),
                endpoint: &format!("PATCH /v3/mods/{mod_id}"),
                payload_json: &payload_json,
                reason: &reason,
            })?;
            Ok(pending_proposal_result(&action))
        }
        "propose_bug_triage" => {
            let bug_id = req_str(&args, "bug_id")?;
            let mod_id = opt_str(&args, "mod_id");
            let status = opt_str(&args, "status");
            let priority = opt_str(&args, "priority");
            let fixed_version = opt_str(&args, "fixed_version");
            let clear_fixed_version = args
                .get("clear_fixed_version")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let reason = req_str(&args, "reason")?;
            let payload_json = serde_json::to_string(&json!({
                "bug_id": bug_id,
                "mod_id": mod_id,
                "status": status,
                "priority": priority,
                "fixed_version": fixed_version,
                "clear_fixed_version": clear_fixed_version
            }))
            .map_err(|e| AppError::Internal(e.to_string()))?;
            let action = ctx.db.create_pending_ai_action(NewPendingAiAction {
                source,
                action_type: "bug_triage",
                mod_id: mod_id.as_deref(),
                target_label: &format!("Bug #{bug_id} triage"),
                endpoint: &format!("PATCH /v3/mod-bugs/{bug_id}"),
                payload_json: &payload_json,
                reason: &reason,
            })?;
            Ok(pending_proposal_result(&action))
        }
        "propose_bug_reply" => {
            let bug_id = req_str(&args, "bug_id")?;
            let mod_id = opt_str(&args, "mod_id");
            let content = req_str(&args, "content")?;
            let reason = req_str(&args, "reason")?;
            let payload_json = serde_json::to_string(&json!({
                "bug_id": bug_id,
                "mod_id": mod_id,
                "content": content
            }))
            .map_err(|e| AppError::Internal(e.to_string()))?;
            let action = ctx.db.create_pending_ai_action(NewPendingAiAction {
                source,
                action_type: "bug_reply",
                mod_id: mod_id.as_deref(),
                target_label: &format!("Bug #{bug_id} reply"),
                endpoint: &format!("POST /v3/mod-bugs/{bug_id}/replies"),
                payload_json: &payload_json,
                reason: &reason,
            })?;
            Ok(pending_proposal_result(&action))
        }
        "propose_changelog_entry" => {
            let mod_id = req_str(&args, "mod_id")?;
            let version = req_str(&args, "version")?;
            let changelog = req_str(&args, "changelog")?;
            let reason = req_str(&args, "reason")?;
            let payload_json = serde_json::to_string(&json!({
                "mod_id": mod_id,
                "version": version,
                "changelog": changelog
            }))
            .map_err(|e| AppError::Internal(e.to_string()))?;
            let action = ctx.db.create_pending_ai_action(NewPendingAiAction {
                source,
                action_type: "changelog_add",
                mod_id: Some(&mod_id),
                target_label: &format!("Mod #{mod_id} changelog v{version}"),
                endpoint: &format!("POST /v3/mods/{mod_id}/changelogs"),
                payload_json: &payload_json,
                reason: &reason,
            })?;
            Ok(pending_proposal_result(&action))
        }
        _ => Err(AppError::ValidationFailed(format!(
            "Unknown tool '{name}'."
        ))),
    }
}

pub async fn approve_and_execute_pending_action(
    db: &Database,
    nexus: &NexusClient,
    action_id: i64,
) -> Result<PendingAiAction, AppError> {
    let action = db
        .get_pending_ai_action(action_id)?
        .ok_or_else(|| AppError::NotFound(format!("Pending action #{action_id} not found")))?;
    if action.status != "pending" {
        return Err(AppError::ValidationFailed(format!(
            "Pending action #{action_id} is already '{}'.",
            action.status
        )));
    }

    let payload: Value = serde_json::from_str(&action.payload_json)
        .map_err(|e| AppError::Parse(format!("Invalid pending action payload: {e}")))?;

    let exec_result: Result<String, AppError> = match action.action_type.as_str() {
        "mod_text_update" => {
            let mod_id = req_str(&payload, "mod_id")?;
            let summary = opt_str(&payload, "summary");
            let description = opt_str(&payload, "description");
            let live = nexus.get_mod_details(&mod_id).await?;
            let before = crate::db::editor_repo::TextBase {
                summary: live.summary.unwrap_or_default(),
                description: live.description.unwrap_or_default(),
            };
            if payload["expected"] != json!(before) {
                return Err(AppError::ValidationFailed("Remote text has changed or the proposal predates revision checks. Request a fresh proposal.".into()));
            }
            let summary = summary.map(|s| crate::nexus::v3_mods::collapse_whitespace(&s));
            let res = nexus
                .edit_mod_text(&mod_id, summary.clone(), description.clone())
                .await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "PATCH",
                endpoint: &format!("/v3/mods/{mod_id}"),
                mod_id: Some(&mod_id),
                summary: &format!("Approved AI/MCP text update: {}", action.reason),
                status_code: None,
                success: res.is_ok(),
                result_message: &match &res {
                    Ok(_) => "Mod text updated (204)".to_string(),
                    Err(e) => e.to_string(),
                },
            });
            res?;
            db.record_revision(
                &mod_id,
                Some(summary.as_deref().unwrap_or(&before.summary)),
                Some(description.as_deref().unwrap_or(&before.description)),
                Some(&before),
                Some(&action.reason),
                None,
            )?;
            Ok("Mod text updated on Nexus (204).".to_string())
        }
        "bug_triage" => {
            let bug_id = req_str(&payload, "bug_id")?;
            let mod_id = opt_str(&payload, "mod_id");
            let status = opt_str(&payload, "status");
            let priority = opt_str(&payload, "priority");
            let fixed_version = opt_str(&payload, "fixed_version");
            let clear_fv = payload
                .get("clear_fixed_version")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let fv_patch = if clear_fv {
                PatchField::Null
            } else if let Some(v) = fixed_version {
                if v.trim().is_empty() {
                    PatchField::Null
                } else {
                    PatchField::Value(v)
                }
            } else {
                PatchField::Absent
            };
            let res = nexus
                .update_mod_bug(&bug_id, status, priority, fv_patch)
                .await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "PATCH",
                endpoint: &format!("/v3/mod-bugs/{bug_id}"),
                mod_id: mod_id.as_deref(),
                summary: &format!("Approved AI/MCP bug triage: {}", action.reason),
                status_code: None,
                success: res.is_ok(),
                result_message: &match &res {
                    Ok(_) => "Bug updated".to_string(),
                    Err(e) => e.to_string(),
                },
            });
            res?;
            Ok(format!("Bug #{bug_id} updated on Nexus."))
        }
        "bug_reply" => {
            let bug_id = req_str(&payload, "bug_id")?;
            let mod_id = opt_str(&payload, "mod_id");
            let content = req_str(&payload, "content")?;
            let res = nexus.reply_to_mod_bug(&bug_id, content).await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "POST",
                endpoint: &format!("/v3/mod-bugs/{bug_id}/replies"),
                mod_id: mod_id.as_deref(),
                summary: &format!("Approved AI/MCP bug reply: {}", action.reason),
                status_code: None,
                success: res.is_ok(),
                result_message: &match &res {
                    Ok(r) => format!("Reply {} posted", r.id),
                    Err(e) => e.to_string(),
                },
            });
            let reply = res?;
            Ok(format!("Posted reply {} to bug #{bug_id}.", reply.id))
        }
        "changelog_add" => {
            let mod_id = req_str(&payload, "mod_id")?;
            let version = req_str(&payload, "version")?;
            let changelog = req_str(&payload, "changelog")?;
            let res = nexus
                .add_mod_changelog(&mod_id, version.clone(), changelog)
                .await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "POST",
                endpoint: &format!("/v3/mods/{mod_id}/changelogs"),
                mod_id: Some(&mod_id),
                summary: &format!("Approved AI/MCP changelog v{version}: {}", action.reason),
                status_code: None,
                success: res.is_ok(),
                result_message: &match &res {
                    Ok(_) => "Changelog appended".to_string(),
                    Err(e) => e.to_string(),
                },
            });
            res?;
            Ok(format!("Appended changelog for v{version}."))
        }
        other => Err(AppError::ValidationFailed(format!(
            "Unsupported pending action type '{other}'."
        ))),
    };

    match exec_result {
        Ok(msg) => db.resolve_pending_ai_action(action_id, "executed", &msg),
        Err(err) => {
            let _ = db.resolve_pending_ai_action(action_id, "failed", &err.to_string());
            Err(err)
        }
    }
}

async fn ensure_user(ctx: &ToolContext) -> Result<ValidatedUser, AppError> {
    {
        let guard = ctx.current_user.read().await;
        if let Some(ref u) = *guard {
            return Ok(u.clone());
        }
    }
    let user = ctx.nexus.validate_current_auth().await?;
    let mut guard = ctx.current_user.write().await;
    *guard = Some(user.clone());
    Ok(user)
}

fn pending_proposal_result(action: &PendingAiAction) -> Value {
    json!({
        "pending_action_id": action.id,
        "status": "pending_user_approval",
        "target": action.target_label,
        "endpoint": action.endpoint,
        "message": "Queued for explicit author confirmation in ModDeck (AI & MCP -> Pending Approvals)."
    })
}

fn req_str(args: &Value, key: &str) -> Result<String, AppError> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::ValidationFailed(format!("Missing required argument '{key}'.")))
}

fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallSummary {
    pub tool_name: String,
    pub ok: bool,
    pub summary: String,
}
