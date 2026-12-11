use std::collections::HashMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BugReadState {
    pub bug_id: String,
    pub last_seen_activity_at: String,
    pub seen_reply_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplyTemplate {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Database {
    pub fn get_bug_read_states(&self) -> Result<HashMap<String, BugReadState>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT bug_id, last_seen_activity_at, seen_reply_count FROM bug_read_state",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(BugReadState {
                bug_id: r.get(0)?,
                last_seen_activity_at: r.get(1)?,
                seen_reply_count: r.get::<_, i64>(2)?.max(0) as u64,
            })
        })?;
        let mut map = HashMap::new();
        for r in rows {
            let item = r?;
            map.insert(item.bug_id.clone(), item);
        }
        Ok(map)
    }

    pub fn mark_bug_read(
        &self,
        bug_id: &str,
        last_activity_at: &str,
        reply_count: u64,
    ) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO bug_read_state (bug_id, last_seen_activity_at, seen_reply_count)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(bug_id) DO UPDATE SET
                last_seen_activity_at = excluded.last_seen_activity_at,
                seen_reply_count = excluded.seen_reply_count",
            params![bug_id, last_activity_at, reply_count as i64],
        )?;
        Ok(())
    }

    pub fn list_reply_templates(&self) -> Result<Vec<ReplyTemplate>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, body, created_at, updated_at
             FROM reply_templates
             ORDER BY title COLLATE NOCASE ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ReplyTemplate {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                created_at: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_reply_template(
        &self,
        id: Option<i64>,
        title: &str,
        body: &str,
    ) -> Result<ReplyTemplate, AppError> {
        let t = title.trim();
        let b = body.trim();
        if t.is_empty() || b.is_empty() {
            return Err(AppError::ValidationFailed(
                "Template title and body are required.".into(),
            ));
        }
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        let template_id = match id {
            Some(existing_id) => {
                conn.execute(
                    "UPDATE reply_templates SET title = ?2, body = ?3, updated_at = ?4 WHERE id = ?1",
                    params![existing_id, t, b, now],
                )?;
                existing_id
            }
            None => {
                conn.execute(
                    "INSERT INTO reply_templates (title, body, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![t, b, now, now],
                )?;
                conn.last_insert_rowid()
            }
        };

        let item = conn.query_row(
            "SELECT id, title, body, created_at, updated_at FROM reply_templates WHERE id = ?1",
            [template_id],
            |r| {
                Ok(ReplyTemplate {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    body: r.get(2)?,
                    created_at: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            },
        )?;
        Ok(item)
    }

    pub fn delete_reply_template(&self, id: i64) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM reply_templates WHERE id = ?1", [id])?;
        Ok(())
    }
}
