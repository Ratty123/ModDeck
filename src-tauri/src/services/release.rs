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
    pub changelog: Option<String>,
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
    app: &AppHandle,
    stage: &str,
    bytes_sent: u64,
    total_bytes: u64,
    message: impl Into<String>,
) {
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
    app: &AppHandle,
    nexus: &NexusClient,
    db: &Database,
    req: ReleaseRequest,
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
    let digest = compute_file_digest(&path).await?;
    let total_size = digest.size_bytes;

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

    emit_progress(
        app,
        "finalising",
        total_size,
        total_size,
        "Finalising upload...",
    );
    nexus.finalise_upload(&upload_id).await?;

    emit_progress(
        app,
        "processing",
        total_size,
        total_size,
        "Waiting for Nexus to finish processing upload...",
    );
    nexus
        .wait_until_upload_available(&upload_id, 60, Duration::from_secs(2))
        .await?;

    let is_new_version = req.existing_file_id.is_some();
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

    let mut changelog_posted = false;
    if let Some(ref cl) = req.changelog {
        if !cl.trim().is_empty() {
            emit_progress(
                app,
                "changelog",
                total_size,
                total_size,
                "Appending changelog...",
            );
            let cl_res = nexus
                .add_mod_changelog(&req.mod_id, req.version.clone(), cl.clone())
                .await;
            let _ = db.record_write_audit(NewWriteAudit {
                method: "POST",
                endpoint: &format!("/v3/mods/{}/changelogs", req.mod_id),
                mod_id: Some(&req.mod_id),
                summary: &format!("Append changelog for v{}", req.version),
                status_code: None,
                success: cl_res.is_ok(),
                result_message: &match &cl_res {
                    Ok(_) => "Changelog appended".to_string(),
                    Err(e) => e.to_string(),
                },
            });
            cl_res?;
            changelog_posted = true;
        }
    }

    let _ = db.record_upload_history(NewUploadHistory {
        mod_id: req.mod_id.clone(),
        mod_name: req.mod_name.clone(),
        file_id: req.existing_file_id.clone(),
        file_name: req.name,
        version: req.version,
        file_category: req.file_category,
        archive_filename,
        size_bytes: total_size,
        md5_hex: Some(digest.md5_hex.clone()),
        upload_id: Some(upload_id.clone()),
        is_new_version,
        changelog_posted,
        status: "published".to_string(),
        error_message: None,
    });

    emit_progress(app, "done", total_size, total_size, "Release published.");
    Ok(ReleaseResult {
        upload_id,
        created_id: created.id,
        changelog_posted,
        md5_hex: digest.md5_hex,
    })
}

pub fn list_uploads(db: &Database, limit: u32) -> Result<Vec<UploadHistoryEntry>, AppError> {
    db.list_upload_history(limit)
}
