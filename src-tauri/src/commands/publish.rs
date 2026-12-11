use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::db::uploads_repo::UploadHistoryEntry;
use crate::nexus::models::{ModChangelog, ModFileVersionItem, ModFileWithAggregates};
use crate::nexus::v3_uploads::{compute_file_digest, SINGLE_PART_MAX_BYTES};
use crate::services::release::{
    execute_release_publish, list_uploads, ReleaseRequest, ReleaseResult,
};
use crate::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct ArchiveProbeResult {
    pub filename: String,
    pub size_bytes: u64,
    pub md5_hex: String,
    pub uses_multipart: bool,
}

#[tauri::command]
pub async fn list_mod_files(
    mod_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ModFileWithAggregates>, String> {
    state
        .nexus
        .get_mod_files(&mod_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn list_mod_file_versions(
    file_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ModFileVersionItem>, String> {
    state
        .nexus
        .get_mod_file_versions(&file_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn list_mod_changelogs(
    mod_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ModChangelog>, String> {
    state
        .nexus
        .get_mod_changelogs(&mod_id)
        .await
        .map_err(String::from)
}

#[tauri::command]
pub async fn probe_archive(file_path: String) -> Result<ArchiveProbeResult, String> {
    let path = PathBuf::from(&file_path);
    let filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("archive")
        .to_string();
    let digest = compute_file_digest(&path).await.map_err(String::from)?;
    Ok(ArchiveProbeResult {
        filename,
        size_bytes: digest.size_bytes,
        md5_hex: digest.md5_hex,
        uses_multipart: digest.size_bytes > SINGLE_PART_MAX_BYTES,
    })
}

#[tauri::command]
pub async fn publish_release(
    app: AppHandle,
    request: ReleaseRequest,
    state: State<'_, AppState>,
) -> Result<ReleaseResult, String> {
    let owner = super::workspace::author(&state).await?;
    let _lock = state
        .upload_lock
        .try_lock()
        .map_err(|_| "Another release is already uploading.")?;
    execute_release_publish(
        Some(&app),
        &state.nexus,
        &state.db,
        request,
        owner,
        state.upload_cancel.subscribe(),
    )
    .await
    .map_err(String::from)
}

#[tauri::command]
pub async fn list_upload_history(
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<Vec<UploadHistoryEntry>, String> {
    list_uploads(&state.db, limit.unwrap_or(50)).map_err(String::from)
}
#[tauri::command]
pub fn cancel_upload(state: State<'_, AppState>) {
    let _ = state.upload_cancel.send(());
}

#[tauri::command]
pub async fn publish_changelog(
    mod_id: String,
    version: String,
    content: String,
    upload_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<(), String> {
    crate::services::release::finish_changelog(
        &state.nexus,
        &state.db,
        mod_id,
        version,
        content,
        upload_ids,
    )
    .await
    .map_err(String::from)
}
