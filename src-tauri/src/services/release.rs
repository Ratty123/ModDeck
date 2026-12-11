use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use crate::db::audit_repo::NewWriteAudit;
use crate::db::uploads_repo::{NewUploadHistory, UploadHistoryEntry};
use crate::db::Database;
use crate::error::AppError;
use crate::nexus::models::{CreateModFileRequest, CreateModFileVersionRequest};
use crate::nexus::v3_mods::validate_version_string;
use crate::nexus::v3_uploads::{
    compute_file_digest, validate_file_category, validate_file_name, SINGLE_PART_MAX_BYTES,
};
use crate::nexus::NexusClient;

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseRequest {
    pub mod_id: String,
    pub mod_name: String,
    pub file_path: String,
    pub existing_file_id: Option<String>,
    pub name: String,
    pub version: String,
    pub file_category: String,
    pub description: Option<String>,
    pub primary_mod_manager_download: bool,
    pub allow_mod_manager_download: bool,
    pub show_requirements_pop_up: bool,
    pub update_mod_version: bool,
    pub archive_existing_file: bool,
    pub step_id: String,
    pub expected_md5: String,
    pub changelog_pending: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReleaseResult {
    pub upload_id: String,
    pub created_id: String,
    pub changelog_posted: bool,
    pub md5_hex: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UploadProgressEvent {
    pub stage: String,
    pub bytes_sent: u64,
    pub total_bytes: u64,
    pub percent: u8,
    pub message: String,
}

fn emit_progress(
    app: Option<&AppHandle>,
    stage: &str,
    bytes_sent: u64,
    total_bytes: u64,
    message: impl Into<String>,
) {
    let Some(app) = app else {
        return;
    };
    let percent = bytes_sent
        .min(total_bytes)
        .saturating_mul(100)
        .checked_div(total_bytes)
        .unwrap_or(0) as u8;
    let _ = app.emit(
        "upload-progress",
        UploadProgressEvent {
            stage: stage.to_string(),
            bytes_sent,
            total_bytes,
            percent,
            message: message.into(),
        },
    );
}

pub async fn execute_release_publish(
    app: Option<&AppHandle>,
    nexus: &NexusClient,
    db: &Database,
    req: ReleaseRequest,
    owner: u64,
    mut cancel: tokio::sync::watch::Receiver<()>,
) -> Result<ReleaseResult, AppError> {
    validate_file_name(&req.name)?;
    validate_version_string(&req.version)?;
    validate_file_category(&req.file_category, req.primary_mod_manager_download)?;
    if let Some(ref desc) = req.description {
        if desc.len() > 255 {
            return Err(AppError::ValidationFailed(
                "File description must be 255 characters or fewer.".into(),
            ));
        }
    }

    let path = PathBuf::from(&req.file_path);
    let archive_filename = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::UploadFailed("Invalid archive filename.".into()))?
        .to_string();

    emit_progress(app, "hashing", 0, 100, "Computing archive MD5 checksum...");
    let digest = tokio::select! {
        biased;
        _=cancel.changed()=>return Err(AppError::UploadFailed("Transfer cancelled during verification.".into())),
        digest=compute_file_digest(&path)=>digest?,
    };
    let total_size = digest.size_bytes;

    if req.expected_md5 != digest.md5_hex {
        return Err(AppError::ValidationFailed(
            "Archive changed since review. Inspect it again.".into(),
        ));
    }
    let previous = db.checkpoint(owner, &req.step_id)?;
    if previous.as_ref().is_some_and(|p| p.md5 != digest.md5_hex) {
        return Err(AppError::ValidationFailed(
            "This upload belongs to a different archive.".into(),
        ));
    }
    let prepare = async {
        let (upload_id, phase) = if let Some(ref p) = previous {
            (p.upload_id.clone(), p.phase.as_str())
        } else {
            let upload_id = if total_size <= SINGLE_PART_MAX_BYTES {
                emit_progress(
                    app,
                    "creating_session",
                    0,
                    total_size,
                    "Creating single-part upload session...",
                );
                let session = nexus
                    .create_single_part_upload(total_size, &archive_filename, &digest.md5_hex)
                    .await?;
                let presigned = session.presigned_url.clone().ok_or_else(|| {
                    AppError::UploadFailed("Upload session did not return a presigned_url.".into())
                })?;
                emit_progress(app, "uploading", 0, total_size, "Uploading archive...");
                nexus
                    .upload_single_part_bytes(&presigned, &path, &archive_filename, &digest)
                    .await?;
                emit_progress(
                    app,
                    "uploading",
                    total_size,
                    total_size,
                    "Archive bytes uploaded.",
                );
                session.id
            } else {
                emit_progress(
                    app,
                    "creating_session",
                    0,
                    total_size,
                    "Creating multipart upload session...",
                );
                let session = nexus
                    .create_multipart_upload(total_size, &archive_filename)
                    .await?;
                emit_progress(app, "uploading", 0, total_size, "Uploading parts...");
                nexus
                    .upload_multipart_parts(&session, &path, total_size, |sent, total| {
                        emit_progress(
                            app,
                            "uploading",
                            sent,
                            total,
                            format!("Uploaded {sent} / {total} bytes"),
                        );
                    })
                    .await?;
                session.id
            };

            db.track_upload(
                owner,
                &req.step_id,
                &upload_id,
                &digest.md5_hex,
                "uploaded",
                None,
            )?;
            (upload_id, "uploaded")
        };
        if phase == "uploaded" {
            emit_progress(
                app,
                "finalising",
                total_size,
                total_size,
                "Finalising upload...",
            );
            if previous.is_none()
                || !matches!(
                    nexus.get_upload_status(&upload_id).await?.state.as_str(),
                    "available" | "processing"
                )
            {
                nexus.finalise_upload(&upload_id).await?;
            }
            db.track_upload(
                owner,
                &req.step_id,
                &upload_id,
                &digest.md5_hex,
                "processing",
                None,
            )?;
        }
        if matches!(phase, "uploaded" | "processing") {
            emit_progress(
                app,
                "processing",
                total_size,
                total_size,
                "Waiting for Nexus to process the upload...",
            );
            nexus
                .wait_until_upload_available(&upload_id, 60, Duration::from_secs(2))
                .await?;
        }
        Ok::<String, AppError>(upload_id)
    };
    let upload_id = tokio::select! {
        biased;
        _=cancel.changed()=>return Err(AppError::UploadFailed("Transfer cancelled before file creation.".into())),
        outcome=prepare=>outcome?,
    };
    let is_new_version = req.existing_file_id.is_some();
    let created_id = if let Some(id) = previous.as_ref().and_then(|p| p.created_id.clone()) {
        id
    } else {
        if previous.as_ref().is_some_and(|p| p.phase == "attaching") {
            // An interrupted POST may already have succeeded. Never replay it blindly.
            let files = nexus.get_mod_files(&req.mod_id).await?;
            for file in files.iter().filter(|f| {
                req.existing_file_id
                    .as_ref()
                    .map_or_else(|| f.name == req.name, |id| id == &f.id)
            }) {
                if nexus
                    .get_mod_file_versions(&file.id)
                    .await?
                    .iter()
                    .any(|v| v.version == req.version)
                {
                    return Err(AppError::ValidationFailed("Nexus already lists this version. Verify it and reconcile the step in the release plan.".into()));
                }
            }
        }
        if cancel.has_changed().unwrap_or(true) {
            return Err(AppError::UploadFailed(
                "Transfer cancelled before file creation.".into(),
            ));
        }
        db.track_upload(
            owner,
            &req.step_id,
            &upload_id,
            &digest.md5_hex,
            "attaching",
            None,
        )?;
        let created = if let Some(ref file_id) = req.existing_file_id {
            emit_progress(
                app,
                "attaching",
                total_size,
                total_size,
                "Attaching new version to existing mod file...",
            );
            let res = nexus
                .create_mod_file_version(
                    file_id,
                    CreateModFileVersionRequest {
                        upload_id: upload_id.clone(),
                        name: req.name.clone(),
                        version: req.version.clone(),
                        file_category: req.file_category.clone(),
                        description: req.description.clone().filter(|s| !s.trim().is_empty()),
                        primary_mod_manager_download: Some(req.primary_mod_manager_download),
                        allow_mod_manager_download: req.allow_mod_manager_download,
                        show_requirements_pop_up: req.show_requirements_pop_up,
                        update_mod_version: req.update_mod_version,
                        archive_existing_file: req.archive_existing_file,
                    },
                )
                .await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "POST",
                endpoint: &format!("/v3/mod-files/{file_id}/versions"),
                mod_id: Some(&req.mod_id),
                summary: &format!("Upload new file version '{}' v{}", req.name, req.version),
                status_code: None,
                success: res.is_ok(),
                result_message: &match &res {
                    Ok(v) => format!("Created file version {}", v.id),
                    Err(e) => e.to_string(),
                },
            });
            res?
        } else {
            emit_progress(
                app,
                "attaching",
                total_size,
                total_size,
                "Creating new mod file on Nexus...",
            );
            let res = nexus
                .create_mod_file(CreateModFileRequest {
                    upload_id: upload_id.clone(),
                    mod_id: req.mod_id.clone(),
                    name: req.name.clone(),
                    version: req.version.clone(),
                    file_category: req.file_category.clone(),
                    description: req.description.clone().filter(|s| !s.trim().is_empty()),
                    primary_mod_manager_download: req.primary_mod_manager_download,
                    allow_mod_manager_download: req.allow_mod_manager_download,
                    show_requirements_pop_up: req.show_requirements_pop_up,
                    update_mod_version: req.update_mod_version,
                })
                .await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "POST",
                endpoint: "/v3/mod-files",
                mod_id: Some(&req.mod_id),
                summary: &format!("Create mod file '{}' v{}", req.name, req.version),
                status_code: None,
                success: res.is_ok(),
                result_message: &match &res {
                    Ok(v) => format!("Created mod file {}", v.id),
                    Err(e) => e.to_string(),
                },
            });
            res?
        };

        db.track_upload(
            owner,
            &req.step_id,
            &upload_id,
            &digest.md5_hex,
            "attached",
            Some(&created.id),
        )?;
        created.id
    };
    let changelog_posted = false;
    db.record_upload_history(NewUploadHistory {
        mod_id: req.mod_id.clone(),
        mod_name: req.mod_name.clone(),
        file_id: Some(
            req.existing_file_id
                .clone()
                .unwrap_or_else(|| created_id.clone()),
        ),
        file_name: req.name,
        version: req.version,
        file_category: req.file_category,
        archive_filename,
        size_bytes: total_size,
        md5_hex: Some(digest.md5_hex.clone()),
        upload_id: Some(upload_id.clone()),
        is_new_version,
        changelog_posted,
        status: if req.changelog_pending {
            "changelog pending"
        } else {
            "published"
        }
        .into(),
        error_message: None,
    })?;

    emit_progress(app, "done", total_size, total_size, "Release published.");
    Ok(ReleaseResult {
        upload_id,
        created_id,
        changelog_posted,
        md5_hex: digest.md5_hex,
    })
}

pub fn list_uploads(db: &Database, limit: u32) -> Result<Vec<UploadHistoryEntry>, AppError> {
    db.list_upload_history(limit)
}
pub async fn finish_changelog(
    nexus: &NexusClient,
    db: &Database,
    mod_id: String,
    version: String,
    content: String,
    upload_ids: Vec<String>,
) -> Result<(), AppError> {
    let existing = nexus.get_mod_changelogs(&mod_id).await?;
    if !existing.iter().any(|c| {
        c.version == version
            && (c.entries.iter().any(|s| s.trim() == content.trim())
                || c.entries.join("\n").trim() == content.trim())
    }) {
        let result = nexus
            .add_mod_changelog(&mod_id, version.clone(), content)
            .await;
        db.record_write_audit(crate::db::audit_repo::NewWriteAudit {
            method: "POST",
            endpoint: &format!("/v3/mods/{mod_id}/changelogs"),
            mod_id: Some(&mod_id),
            summary: &format!("Append changelog for v{version}"),
            status_code: None,
            success: result.is_ok(),
            result_message: &match &result {
                Ok(_) => "Changelog appended".into(),
                Err(e) => e.to_string(),
            },
        })?;
        result?;
    }
    db.mark_changelog(&mod_id, upload_ids)
}
