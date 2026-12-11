use std::path::Path;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use md5::{Digest, Md5};
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use reqwest::Method;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::time::sleep;

use crate::error::AppError;
use crate::nexus::models::{
    CreateModFileRequest, CreateModFileVersionRequest, CreateModFileVersionSuccess,
    CreateMultipartUploadRequest, CreateSinglePartUploadRequest, CreatedModFileVersion,
    MultipartUploadSession, UploadModFile, UploadSession, V3DataEnvelope,
};
use crate::nexus::v3_mods::validate_version_string;
use crate::nexus::NexusClient;

pub const SINGLE_PART_MAX_BYTES: u64 = 100 * 1024 * 1024; // 100 MiB

#[derive(Debug, Clone)]
pub struct FileDigest {
    pub size_bytes: u64,
    pub md5_hex: String,
    pub md5_base64: String,
}

pub async fn compute_file_digest(path: &Path) -> Result<FileDigest, AppError> {
    let mut file = File::open(path)
        .await
        .map_err(|e| AppError::UploadFailed(format!("Could not open file: {e}")))?;
    let meta = file
        .metadata()
        .await
        .map_err(|e| AppError::UploadFailed(format!("Could not read file metadata: {e}")))?;
    if !meta.is_file() {
        return Err(AppError::UploadFailed(
            "Selected path is not a file.".into(),
        ));
    }
    let size_bytes = meta.len();
    if size_bytes == 0 {
        return Err(AppError::UploadFailed(
            "Archive file is empty (0 bytes).".into(),
        ));
    }

    let mut hasher = Md5::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .await
            .map_err(|e| AppError::UploadFailed(format!("Failed reading file for MD5: {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let raw: [u8; 16] = digest.into();
    let md5_hex = raw.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let md5_base64 = BASE64.encode(raw);

    Ok(FileDigest {
        size_bytes,
        md5_hex,
        md5_base64,
    })
}

pub fn validate_file_name(name: &str) -> Result<(), AppError> {
    let valid = !name.is_empty()
        && name.len() <= 50
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b' ' | b'_' | b'\'' | b'(' | b')' | b'.' | b'-')
        });
    if !valid {
        return Err(AppError::ValidationFailed(
            "File name must be 1 to 50 characters using letters, digits, spaces, and _ ' ( ) . -"
                .into(),
        ));
    }
    Ok(())
}

pub fn validate_file_category(category: &str, is_primary: bool) -> Result<(), AppError> {
    if !matches!(category, "main" | "optional" | "miscellaneous") {
        return Err(AppError::ValidationFailed(
            "File category must be main, optional, or miscellaneous.".into(),
        ));
    }
    if is_primary && category != "main" {
        return Err(AppError::ValidationFailed(
            "Only a main file can be marked as the primary mod manager download.".into(),
        ));
    }
    Ok(())
}

impl NexusClient {
    pub async fn create_single_part_upload(
        &self,
        size_bytes: u64,
        filename: &str,
        md5_hex: &str,
    ) -> Result<UploadSession, AppError> {
        let payload = CreateSinglePartUploadRequest {
            size_bytes,
            filename: filename.to_string(),
            md5: md5_hex.to_string(),
        };
        let url = self.v3_url("/uploads");
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&payload))
            .await?;
        let env: V3DataEnvelope<UploadSession> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn upload_single_part_bytes(
        &self,
        presigned_url: &str,
        file_path: &Path,
        filename: &str,
        digest: &FileDigest,
    ) -> Result<(), AppError> {
        let bytes = tokio::fs::read(file_path).await.map_err(|e| {
            AppError::UploadFailed(format!("Failed reading archive for upload: {e}"))
        })?;
        let disposition = format!("attachment; filename=\"{filename}\"");
        let resp = self
            .http()
            .put(presigned_url)
            .header(CONTENT_DISPOSITION, disposition)
            .header("Content-MD5", &digest.md5_base64)
            .header(CONTENT_LENGTH, digest.size_bytes)
            .body(bytes)
            .send()
            .await
            .map_err(|e| AppError::UploadFailed(format!("Storage PUT failed: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::UploadFailed(format!(
                "Storage rejected upload (HTTP {status}): {body}"
            )));
        }
        Ok(())
    }

    pub async fn create_multipart_upload(
        &self,
        size_bytes: u64,
        filename: &str,
    ) -> Result<MultipartUploadSession, AppError> {
        let payload = CreateMultipartUploadRequest {
            size_bytes,
            filename: filename.to_string(),
        };
        let url = self.v3_url("/uploads/multipart");
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&payload))
            .await?;
        let env: V3DataEnvelope<MultipartUploadSession> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn upload_multipart_parts<F>(
        &self,
        session: &MultipartUploadSession,
        file_path: &Path,
        total_size: u64,
        mut on_progress: F,
    ) -> Result<(), AppError>
    where
        F: FnMut(u64, u64),
    {
        if session.part_size_bytes == 0 || session.part_presigned_urls.is_empty() {
            return Err(AppError::UploadFailed(
                "Multipart upload session returned invalid part metadata.".into(),
            ));
        }

        let mut file = File::open(file_path).await.map_err(|e| {
            AppError::UploadFailed(format!("Failed opening archive for multipart upload: {e}"))
        })?;
        let mut completed_parts: Vec<(usize, String)> =
            Vec::with_capacity(session.part_presigned_urls.len());
        let mut uploaded_bytes = 0u64;

        for (idx, part_url) in session.part_presigned_urls.iter().enumerate() {
            let offset = (idx as u64) * session.part_size_bytes;
            if offset >= total_size {
                break;
            }
            let remaining = total_size - offset;
            let chunk_len = remaining.min(session.part_size_bytes) as usize;
            let mut buf = vec![0u8; chunk_len];
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|e| AppError::UploadFailed(format!("Seek failed: {e}")))?;
            file.read_exact(&mut buf).await.map_err(|e| {
                AppError::UploadFailed(format!("Read part {} failed: {e}", idx + 1))
            })?;

            let resp = self
                .http()
                .put(part_url)
                .header(CONTENT_LENGTH, chunk_len)
                .body(buf)
                .send()
                .await
                .map_err(|e| AppError::UploadFailed(format!("Part {} PUT failed: {e}", idx + 1)))?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(AppError::UploadFailed(format!(
                    "Part {} upload rejected (HTTP {status}): {body}",
                    idx + 1
                )));
            }

            let etag = resp
                .headers()
                .get("etag")
                .and_then(|v| v.to_str().ok())
                .map(|s| s.trim().to_string())
                .ok_or_else(|| {
                    AppError::UploadFailed(format!(
                        "Part {} response missing ETag header.",
                        idx + 1
                    ))
                })?;

            completed_parts.push((idx + 1, etag));
            uploaded_bytes += chunk_len as u64;
            on_progress(uploaded_bytes, total_size);
        }

        let xml_body = build_complete_multipart_xml(&completed_parts);
        let resp = self
            .http()
            .post(&session.complete_presigned_url)
            .header(CONTENT_TYPE, "application/xml")
            .body(xml_body)
            .send()
            .await
            .map_err(|e| AppError::UploadFailed(format!("Multipart complete POST failed: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::UploadFailed(format!(
                "Multipart complete rejected (HTTP {status}): {body}"
            )));
        }

        Ok(())
    }

    pub async fn finalise_upload(&self, upload_id: &str) -> Result<UploadSession, AppError> {
        let url = self.v3_url(&format!("/uploads/{upload_id}/finalise"));
        let resp = self.send_authed(Method::POST, &url, |b| b).await?;
        let env: V3DataEnvelope<UploadSession> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn get_upload_status(&self, upload_id: &str) -> Result<UploadSession, AppError> {
        let url = self.v3_url(&format!("/uploads/{upload_id}"));
        let resp = self.send_authed(Method::GET, &url, |b| b).await?;
        let env: V3DataEnvelope<UploadSession> = Self::parse_json(resp).await?;
        Ok(env.data)
    }

    pub async fn wait_until_upload_available(
        &self,
        upload_id: &str,
        max_attempts: usize,
        poll_interval: Duration,
    ) -> Result<UploadSession, AppError> {
        for _ in 0..max_attempts {
            let status = self.get_upload_status(upload_id).await?;
            if status.state == "available" {
                return Ok(status);
            }
            sleep(poll_interval).await;
        }
        Err(AppError::UploadFailed(format!(
            "Upload {upload_id} did not become available within {} polls.",
            max_attempts
        )))
    }

    pub async fn create_mod_file(
        &self,
        req: CreateModFileRequest,
    ) -> Result<CreatedModFileVersion, AppError> {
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
        let version = req.version.clone();
        let url = self.v3_url("/mod-files");
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&req))
            .await?;
        let env: V3DataEnvelope<UploadModFile> = Self::parse_json(resp).await?;
        Ok(CreatedModFileVersion {
            id: env.data.id,
            name: env.data.name,
            version,
        })
    }

    pub async fn create_mod_file_version(
        &self,
        file_id: &str,
        req: CreateModFileVersionRequest,
    ) -> Result<CreatedModFileVersion, AppError> {
        validate_file_name(&req.name)?;
        validate_version_string(&req.version)?;
        validate_file_category(
            &req.file_category,
            req.primary_mod_manager_download.unwrap_or(false),
        )?;
        if let Some(ref desc) = req.description {
            if desc.len() > 255 {
                return Err(AppError::ValidationFailed(
                    "File description must be 255 characters or fewer.".into(),
                ));
            }
        }
        let version = req.version.clone();
        let url = self.v3_url(&format!("/mod-files/{file_id}/versions"));
        let resp = self
            .send_authed(Method::POST, &url, |b| b.json(&req))
            .await?;
        let env: V3DataEnvelope<CreateModFileVersionSuccess> = Self::parse_json(resp).await?;
        Ok(CreatedModFileVersion {
            id: env.data.version.id,
            name: env.data.file.name,
            version,
        })
    }
}

pub fn build_complete_multipart_xml(parts: &[(usize, String)]) -> String {
    let mut xml = String::from("<CompleteMultipartUpload>");
    for (part_number, etag) in parts {
        let escaped = etag
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        xml.push_str("<Part><PartNumber>");
        xml.push_str(&part_number.to_string());
        xml.push_str("</PartNumber><ETag>");
        xml.push_str(&escaped);
        xml.push_str("</ETag></Part>");
    }
    xml.push_str("</CompleteMultipartUpload>");
    xml
}
