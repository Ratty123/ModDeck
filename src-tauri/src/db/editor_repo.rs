use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DescriptionDraft {
    pub mod_id: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DescriptionHistoryEntry {
    pub id: i64,
    pub mod_id: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub published_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReusableBlock {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub updated_at: String,
}

impl Database {
    pub fn save_draft(
        &self,
        mod_id: &str,
        summary: Option<&str>,
        description: Option<&str>,
    ) -> Result<DescriptionDraft, AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO description_drafts (mod_id, summary, description, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(mod_id) DO UPDATE SET
                summary = excluded.summary,
                description = excluded.description,
                updated_at = excluded.updated_at",
            params![mod_id, summary, description, now],
        )?;
        Ok(DescriptionDraft {
            mod_id: mod_id.to_string(),
            summary: summary.map(str::to_string),
            description: description.map(str::to_string),
            updated_at: now,
        })
    }

    pub fn get_draft(&self, mod_id: &str) -> Result<Option<DescriptionDraft>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT mod_id, summary, description, updated_at FROM description_drafts WHERE mod_id = ?1",
            [mod_id],
            |r| {
                Ok(DescriptionDraft {
                    mod_id: r.get(0)?,
                    summary: r.get(1)?,
                    description: r.get(2)?,
                    updated_at: r.get(3)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn delete_draft(&self, mod_id: &str) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM description_drafts WHERE mod_id = ?1", [mod_id])?;
        Ok(())
    }

    pub fn record_description_publish(
        &self,
        mod_id: &str,
        summary: Option<&str>,
        description: Option<&str>,
    ) -> Result<DescriptionHistoryEntry, AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO description_history (mod_id, summary, description, published_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![mod_id, summary, description, now],
        )?;
        let id = conn.last_insert_rowid();
        Ok(DescriptionHistoryEntry {
            id,
            mod_id: mod_id.to_string(),
            summary: summary.map(str::to_string),
            description: description.map(str::to_string),
            published_at: now,
        })
    }

    pub fn list_description_history(
        &self,
        mod_id: &str,
    ) -> Result<Vec<DescriptionHistoryEntry>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, mod_id, summary, description, published_at
             FROM description_history
             WHERE mod_id = ?1
             ORDER BY id DESC
             LIMIT 100",
        )?;
        let rows = stmt.query_map([mod_id], |r| {
            Ok(DescriptionHistoryEntry {
                id: r.get(0)?,
                mod_id: r.get(1)?,
                summary: r.get(2)?,
                description: r.get(3)?,
                published_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_reusable_blocks(&self) -> Result<Vec<ReusableBlock>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, slug, title, content, updated_at
             FROM reusable_blocks
             ORDER BY title COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ReusableBlock {
                id: r.get(0)?,
                slug: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_reusable_block(
        &self,
        id: Option<i64>,
        slug: &str,
        title: &str,
        content: &str,
    ) -> Result<ReusableBlock, AppError> {
        let clean_slug = slug.trim().to_lowercase();
        let clean_title = title.trim();
        if clean_slug.is_empty()
            || !clean_slug
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(AppError::ValidationFailed(
                "Block slug must use only letters, digits, hyphens, and underscores.".into(),
            ));
        }
        if clean_title.is_empty() || content.trim().is_empty() {
            return Err(AppError::ValidationFailed(
                "Block title and content are required.".into(),
            ));
        }

        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        let block_id = match id {
            Some(existing) => {
                conn.execute(
                    "UPDATE reusable_blocks SET slug = ?2, title = ?3, content = ?4, updated_at = ?5 WHERE id = ?1",
                    params![existing, clean_slug, clean_title, content, now],
                )?;
                existing
            }
            None => {
                conn.execute(
                    "INSERT INTO reusable_blocks (slug, title, content, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![clean_slug, clean_title, content, now],
                )?;
                conn.last_insert_rowid()
            }
        };

        conn.query_row(
            "SELECT id, slug, title, content, updated_at FROM reusable_blocks WHERE id = ?1",
            [block_id],
            |r| {
                Ok(ReusableBlock {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    title: r.get(2)?,
                    content: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            },
        )
        .map_err(Into::into)
    }

    pub fn delete_reusable_block(&self, id: i64) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM reusable_blocks WHERE id = ?1", [id])?;
        Ok(())
    }
}
