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
    pub base_summary: Option<String>,
    pub base_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DescriptionHistoryEntry {
    pub id: i64,
    pub mod_id: String,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub published_at: String,
    pub previous_summary: Option<String>,
    pub previous_description: Option<String>,
    pub change_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReusableBlock {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct TextBase {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
}

impl Database {
    pub fn save_draft(
        &self,
        mod_id: &str,
        summary: Option<&str>,
        description: Option<&str>,
    ) -> Result<DescriptionDraft, AppError> {
        self.save_based_draft(mod_id, summary, description, None)
    }

    pub fn save_based_draft(
        &self,
        mod_id: &str,
        summary: Option<&str>,
        description: Option<&str>,
        base: Option<TextBase>,
    ) -> Result<DescriptionDraft, AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO description_drafts (mod_id, summary, description, updated_at,base_summary,base_description)
             VALUES (?1, ?2, ?3, ?4,?5,?6)
             ON CONFLICT(mod_id) DO UPDATE SET
                summary = excluded.summary,
                description = excluded.description,
                base_summary = excluded.base_summary,base_description=excluded.base_description,
                updated_at = excluded.updated_at",
            params![mod_id, summary, description, now,base.as_ref().map(|b|&b.summary),base.as_ref().map(|b|&b.description)],
        )?;
        Ok(DescriptionDraft {
            mod_id: mod_id.to_string(),
            summary: summary.map(str::to_string),
            description: description.map(str::to_string),
            updated_at: now,
            base_summary: base.as_ref().map(|b| b.summary.clone()),
            base_description: base.map(|b| b.description),
        })
    }

    pub fn get_draft(&self, mod_id: &str) -> Result<Option<DescriptionDraft>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT mod_id, summary, description, updated_at,base_summary,base_description FROM description_drafts WHERE mod_id = ?1",
            [mod_id],
            |r| {
                Ok(DescriptionDraft {
                    mod_id: r.get(0)?,
                    summary: r.get(1)?,
                    description: r.get(2)?,
                    updated_at: r.get(3)?,base_summary:r.get(4)?,base_description:r.get(5)?,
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
        self.record_revision(mod_id, summary, description, None, None, None)
    }
    pub fn record_revision(
        &self,
        mod_id: &str,
        summary: Option<&str>,
        description: Option<&str>,
        previous: Option<&TextBase>,
        note: Option<&str>,
        draft_timestamp: Option<&str>,
    ) -> Result<DescriptionHistoryEntry, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let now = chrono::Utc::now().to_rfc3339();
        let previous_summary = previous.map(|b| b.summary.clone());
        let previous_description = previous.map(|b| b.description.clone());
        tx.execute("INSERT INTO description_history (mod_id,summary,description,published_at,previous_summary,previous_description,change_note) VALUES(?,?,?,?,?,?,?)",params![mod_id,summary,description,now,previous_summary,previous_description,note])?;
        let id = tx.last_insert_rowid();
        if let Some(stamp) = draft_timestamp {
            tx.execute(
                "DELETE FROM description_drafts WHERE mod_id=? AND updated_at=?",
                params![mod_id, stamp],
            )?;
        }
        tx.commit()?;
        Ok(DescriptionHistoryEntry {
            previous_summary,
            previous_description,
            change_note: note.map(str::to_string),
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
            "SELECT id, mod_id, summary, description, published_at,previous_summary,previous_description,change_note
             FROM description_history
             WHERE mod_id = ?1
             ORDER BY id DESC",
        )?;
        let rows = stmt.query_map([mod_id], |r| {
            Ok(DescriptionHistoryEntry {
                id: r.get(0)?,
                mod_id: r.get(1)?,
                summary: r.get(2)?,
                description: r.get(3)?,
                published_at: r.get(4)?,
                previous_summary: r.get(5)?,
                previous_description: r.get(6)?,
                change_note: r.get(7)?,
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
