use std::path::Path;

use serde::Serialize;
use tauri::State;

use crate::db::audit_repo::NewWriteAudit;
use crate::db::editor_repo::{DescriptionDraft, DescriptionHistoryEntry, ReusableBlock, TextBase};
use crate::error::AppError;
use crate::AppState;

const MAX_MARKDOWN_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct LoadedModText {
    pub mod_id: String,
    pub name: String,
    pub version: String,
    pub remote_summary: Option<String>,
    pub remote_description: Option<String>,
    pub draft: Option<DescriptionDraft>,
}

#[tauri::command]
pub async fn load_mod_text(
    mod_id: String,
    game_domain: Option<String>,
    game_scoped_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<LoadedModText, String> {
    let details = state
        .nexus
        .get_mod_details(&mod_id)
        .await
        .map_err(String::from)?;

    let mut summary = details.summary;
    if summary.is_none() {
        if let (Some(domain), Some(gsid)) = (game_domain.as_deref(), game_scoped_id.as_deref()) {
            if let Ok(Some(v1_summary)) = state.nexus.get_v1_mod_summary(domain, gsid).await {
                summary = Some(v1_summary);
            }
        }
    }
    if summary.is_none() {
        if let Ok(mods) = state.db.get_dashboard_mods() {
            summary = mods
                .into_iter()
                .find(|m| m.id == mod_id)
                .and_then(|m| m.summary);
        }
    }

    let draft = state.db.get_draft(&mod_id).map_err(String::from)?;
    Ok(LoadedModText {
        mod_id: details.id,
        name: details.name,
        version: details.version,
        remote_summary: summary,
        remote_description: details.description,
        draft,
    })
}

#[tauri::command]
pub async fn save_draft(
    base: Option<TextBase>,
    mod_id: String,
    summary: Option<String>,
    description: Option<String>,
    state: State<'_, AppState>,
) -> Result<DescriptionDraft, String> {
    state
        .db
        .save_based_draft(&mod_id, summary.as_deref(), description.as_deref(), base)
        .map_err(String::from)
}

#[tauri::command]
pub async fn discard_draft(mod_id: String, state: State<'_, AppState>) -> Result<(), String> {
    state.db.delete_draft(&mod_id).map_err(String::from)
}

#[tauri::command]
pub async fn publish_mod_text(
    mod_id: String,
    summary: Option<String>,
    description: Option<String>,
    change_note: Option<String>,
    expected: TextBase,
    draft_timestamp: Option<String>,
    state: State<'_, AppState>,
) -> Result<DescriptionHistoryEntry, String> {
    let cached = state
        .db
        .get_dashboard_mods()?
        .into_iter()
        .find(|m| m.id == mod_id);
    let live = load_mod_text(
        mod_id.clone(),
        cached.as_ref().map(|m| m.game_domain.clone()),
        cached.map(|m| m.game_scoped_id),
        state.clone(),
    )
    .await?;
    if live.remote_description.as_deref().unwrap_or_default() != expected.description
        || live.remote_summary.as_deref().unwrap_or_default() != expected.summary
    {
        return Err(
            "Nexus text changed since review. Refresh and resolve changes before publishing."
                .into(),
        );
    }
    let summary = summary.map(|s| crate::nexus::v3_mods::collapse_whitespace(&s));
    let res = state
        .nexus
        .edit_mod_text(&mod_id, summary.clone(), description.clone())
        .await;

    let audit_summary = change_note.unwrap_or_else(|| {
        format!(
            "Update mod text (summary={}, description={})",
            summary.is_some(),
            description.is_some()
        )
    });
    let _ = state.db.record_write_audit(NewWriteAudit {
        method: "PATCH",
        endpoint: &format!("/v3/mods/{mod_id}"),
        mod_id: Some(&mod_id),
        summary: &audit_summary,
        status_code: None,
        success: res.is_ok(),
        result_message: &match &res {
            Ok(_) => "Mod page text updated (204)".to_string(),
            Err(e) => e.to_string(),
        },
    });

    res.map_err(String::from)?;

    let history = state
        .db
        .record_revision(
            &mod_id,
            Some(summary.as_deref().unwrap_or(&expected.summary)),
            Some(description.as_deref().unwrap_or(&expected.description)),
            Some(&expected),
            Some(&audit_summary),
            draft_timestamp.as_deref(),
        )
        .map_err(String::from)?;
    let _ = state
        .db
        .update_mod_summary_and_version(&mod_id, summary.as_deref(), None);
    Ok(history)
}

#[tauri::command]
pub async fn list_publish_history(
    mod_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<DescriptionHistoryEntry>, String> {
    state
        .db
        .list_description_history(&mod_id)
        .map_err(String::from)
}

#[tauri::command]
pub async fn list_reusable_blocks(
    state: State<'_, AppState>,
) -> Result<Vec<ReusableBlock>, String> {
    state.db.list_reusable_blocks().map_err(String::from)
}

#[tauri::command]
pub async fn save_reusable_block(
    id: Option<i64>,
    slug: String,
    title: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<ReusableBlock, String> {
    state
        .db
        .save_reusable_block(id, &slug, &title, &content)
        .map_err(String::from)
}

#[tauri::command]
pub async fn delete_reusable_block(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    state.db.delete_reusable_block(id).map_err(String::from)
}

#[tauri::command]
pub async fn read_markdown_file(file_path: String) -> Result<String, String> {
    let path = Path::new(&file_path);
    let meta = tokio::fs::metadata(path).await.map_err(|e| {
        String::from(AppError::ValidationFailed(format!(
            "Could not read file metadata: {e}"
        )))
    })?;
    if !meta.is_file() {
        return Err(String::from(AppError::ValidationFailed(
            "Selected path is not a file.".into(),
        )));
    }
    if meta.len() > MAX_MARKDOWN_BYTES {
        return Err(String::from(AppError::ValidationFailed(
            "Markdown file exceeds the 2 MiB limit.".into(),
        )));
    }
    tokio::fs::read_to_string(path).await.map_err(|e| {
        String::from(AppError::ValidationFailed(format!(
            "Could not read UTF-8 Markdown file: {e}"
        )))
    })
}

#[tauri::command]
pub async fn save_text_file(file_path: String, content: String) -> Result<String, String> {
    tokio::fs::write(&file_path, content.as_bytes())
        .await
        .map_err(|e| {
            String::from(AppError::Internal(format!(
                "Could not write output file: {e}"
            )))
        })?;
    Ok(file_path)
}
