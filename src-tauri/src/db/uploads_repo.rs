use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UploadHistoryEntry {
    pub id: i64,
    pub mod_id: String,
    pub mod_name: String,
    pub file_id: Option<String>,
    pub file_name: String,
    pub version: String,
    pub file_category: String,
    pub archive_filename: String,
    pub size_bytes: u64,
    pub md5_hex: Option<String>,
    pub upload_id: Option<String>,
    pub is_new_version: bool,
    pub changelog_posted: bool,
    pub status: String,
    pub error_message: Option<String>,
    pub created_at: String,
}

pub struct NewUploadHistory {
    pub mod_id: String,
    pub mod_name: String,
    pub file_id: Option<String>,
    pub file_name: String,
    pub version: String,
    pub file_category: String,
    pub archive_filename: String,
    pub size_bytes: u64,
    pub md5_hex: Option<String>,
    pub upload_id: Option<String>,
    pub is_new_version: bool,
    pub changelog_posted: bool,
    pub status: String,
    pub error_message: Option<String>,
}

impl Database {
    pub fn record_upload_history(&self, entry: NewUploadHistory) -> Result<i64, AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO upload_history (
                mod_id, mod_name, file_id, file_name, version, file_category,
                archive_filename, size_bytes, md5_hex, upload_id, is_new_version,
                changelog_posted, status, error_message, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                entry.mod_id,
                entry.mod_name,
                entry.file_id,
                entry.file_name,
                entry.version,
                entry.file_category,
                entry.archive_filename,
                entry.size_bytes as i64,
                entry.md5_hex,
                entry.upload_id,
                i32::from(entry.is_new_version),
                i32::from(entry.changelog_posted),
                entry.status,
                entry.error_message,
                now
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_upload_history(&self, limit: u32) -> Result<Vec<UploadHistoryEntry>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, mod_id, mod_name, file_id, file_name, version, file_category,
                    archive_filename, size_bytes, md5_hex, upload_id, is_new_version,
                    changelog_posted, status, error_message, created_at
             FROM upload_history
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map([i64::from(limit)], |r| {
            Ok(UploadHistoryEntry {
                id: r.get(0)?,
                mod_id: r.get(1)?,
                mod_name: r.get(2)?,
                file_id: r.get(3)?,
                file_name: r.get(4)?,
                version: r.get(5)?,
                file_category: r.get(6)?,
                archive_filename: r.get(7)?,
                size_bytes: r.get::<_, i64>(8)?.max(0) as u64,
                md5_hex: r.get(9)?,
                upload_id: r.get(10)?,
                is_new_version: r.get::<_, i32>(11)? != 0,
                changelog_posted: r.get::<_, i32>(12)? != 0,
                status: r.get(13)?,
                error_message: r.get(14)?,
                created_at: r.get(15)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}
