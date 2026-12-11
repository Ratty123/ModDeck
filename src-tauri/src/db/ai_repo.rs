use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingAiAction {
    pub id: i64,
    pub source: String,
    pub action_type: String,
    pub mod_id: Option<String>,
    pub target_label: String,
    pub endpoint: String,
    pub payload_json: String,
    pub reason: String,
    pub status: String,
    pub created_at: String,
    pub resolved_at: Option<String>,
    pub result_message: Option<String>,
}

pub struct NewPendingAiAction<'a> {
    pub source: &'a str,
    pub action_type: &'a str,
    pub mod_id: Option<&'a str>,
    pub target_label: &'a str,
    pub endpoint: &'a str,
    pub payload_json: &'a str,
    pub reason: &'a str,
}

impl Database {
    pub fn create_pending_ai_action(
        &self,
        entry: NewPendingAiAction<'_>,
    ) -> Result<PendingAiAction, AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO pending_ai_actions (
                source, action_type, mod_id, target_label, endpoint, payload_json, reason, status, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'pending', ?8)",
            params![
                entry.source,
                entry.action_type,
                entry.mod_id,
                entry.target_label,
                entry.endpoint,
                entry.payload_json,
                entry.reason,
                now
            ],
        )?;
        let id = conn.last_insert_rowid();
        drop(conn);
        self.get_pending_ai_action(id)?
            .ok_or_else(|| AppError::Database("Failed reading created pending action".into()))
    }

    pub fn get_pending_ai_action(&self, id: i64) -> Result<Option<PendingAiAction>, AppError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT id, source, action_type, mod_id, target_label, endpoint, payload_json,
                    reason, status, created_at, resolved_at, result_message
             FROM pending_ai_actions
             WHERE id = ?1",
            [id],
            map_pending_row,
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn list_pending_ai_actions(
        &self,
        status_filter: Option<&str>,
    ) -> Result<Vec<PendingAiAction>, AppError> {
        let conn = self.lock()?;
        let mut out = Vec::new();
        if let Some(st) = status_filter {
            let mut stmt = conn.prepare(
                "SELECT id, source, action_type, mod_id, target_label, endpoint, payload_json,
                        reason, status, created_at, resolved_at, result_message
                 FROM pending_ai_actions
                 WHERE status = ?1
                 ORDER BY id DESC
                 LIMIT 100",
            )?;
            let rows = stmt.query_map([st], map_pending_row)?;
            for r in rows {
                out.push(r?);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, source, action_type, mod_id, target_label, endpoint, payload_json,
                        reason, status, created_at, resolved_at, result_message
                 FROM pending_ai_actions
                 ORDER BY CASE WHEN status = 'pending' THEN 0 ELSE 1 END, id DESC
                 LIMIT 100",
            )?;
            let rows = stmt.query_map([], map_pending_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        Ok(out)
    }

    pub fn resolve_pending_ai_action(
        &self,
        id: i64,
        status: &str,
        result_message: &str,
    ) -> Result<PendingAiAction, AppError> {
        let conn = self.lock()?;
        let now = chrono::Utc::now().to_rfc3339();
        conn.execute(
            "UPDATE pending_ai_actions
             SET status = ?2, resolved_at = ?3, result_message = ?4
             WHERE id = ?1",
            params![id, status, now, result_message],
        )?;
        drop(conn);
        self.get_pending_ai_action(id)?
            .ok_or_else(|| AppError::NotFound(format!("Pending action #{id} not found")))
    }
}

fn map_pending_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<PendingAiAction> {
    Ok(PendingAiAction {
        id: r.get(0)?,
        source: r.get(1)?,
        action_type: r.get(2)?,
        mod_id: r.get(3)?,
        target_label: r.get(4)?,
        endpoint: r.get(5)?,
        payload_json: r.get(6)?,
        reason: r.get(7)?,
        status: r.get(8)?,
        created_at: r.get(9)?,
        resolved_at: r.get(10)?,
        result_message: r.get(11)?,
    })
}
