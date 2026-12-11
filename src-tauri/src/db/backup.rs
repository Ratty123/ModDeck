use super::Database;
use crate::error::AppError;
use rusqlite::{
    params_from_iter,
    types::{Value as SqlValue, ValueRef},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

// Explicit data allowlist. Do not copy pending approvals, executable paths, service
// configuration, credentials or audit records into or out of portable backups.
const TABLES:&[(&str,&str)]=&[
    ("mod_preferences","1"),("stat_snapshots","1"),("bug_read_state","1"),
    ("description_drafts","1"),("description_history","1"),("reusable_blocks","1"),
    ("reply_templates","1"),("upload_history","1"),
    ("app_settings","key IN ('theme','density','font_size','polling_enabled','polling_interval_minutes','desktop_notifications','minimize_to_tray','hide_nexus_hidden_mods')"),
    ("author_records","author=? AND kind NOT IN ('sync','readmeTrust')"),
    ("activity","author=?"),("release_steps","author=?")
];

#[derive(Serialize, Deserialize)]
pub struct Backup {
    version: u32,
    author: u64,
    created: String,
    tables: BTreeMap<String, Vec<Vec<Value>>>,
}

fn bad() -> AppError {
    AppError::ValidationFailed("Invalid, incompatible or different-author ModDeck backup.".into())
}

impl Database {
    pub fn export_workspace(&self, owner: u64) -> Result<String, AppError> {
        let mut backup = Backup {
            version: 1,
            author: owner,
            created: chrono::Utc::now().to_rfc3339(),
            tables: BTreeMap::new(),
        };
        let conn = self.lock()?;
        let tx = conn.unchecked_transaction()?;
        for &(name, filter) in TABLES {
            let mut query = tx.prepare(&format!("SELECT * FROM {name} WHERE {filter}"))?;
            let n = query.column_count();
            let mut rows = query.query(params_from_iter(filter.contains('?').then_some(owner)))?;
            let mut result = Vec::new();
            while let Some(row) = rows.next()? {
                let mut fields = Vec::new();
                for i in 0..n {
                    fields.push(match row.get_ref(i)? {
                        ValueRef::Null => Value::Null,
                        ValueRef::Text(s) => {
                            Value::from(std::str::from_utf8(s).map_err(|_| bad())?)
                        }
                        ValueRef::Integer(i) => Value::from(i),
                        _ => return Err(bad()),
                    });
                }
                result.push(fields);
            }
            backup.tables.insert(name.into(), result);
        }
        tx.commit()?;
        serde_json::to_string(&backup).map_err(|_| bad())
    }

    pub fn import_workspace(&self, owner: u64, data: &str) -> Result<(), AppError> {
        let backup: Backup = serde_json::from_str(data).map_err(|_| bad())?;
        if backup.version != 1 || backup.author != owner || backup.tables.len() != TABLES.len() {
            return Err(bad());
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        for &(name, filter) in TABLES {
            let rows = backup.tables.get(name).ok_or_else(bad)?;
            tx.execute(
                &format!("DELETE FROM {name} WHERE {filter}"),
                params_from_iter(filter.contains('?').then_some(owner)),
            )?;
            let stmt = tx.prepare(&format!("SELECT * FROM {name} LIMIT 0"))?;
            let n = stmt.column_count();
            let author = stmt.column_index("author").ok();
            let mut insert = tx.prepare(&format!(
                "INSERT INTO {name} VALUES({})",
                vec!["?"; n].join(",")
            ))?;
            for row in rows {
                if row.len() != n || author.is_some_and(|i| row[i].as_u64() != Some(owner)) {
                    return Err(bad());
                }
                if name == "app_settings"
                    && !matches!(
                        row[0].as_str(),
                        Some(
                            "theme"
                                | "density"
                                | "font_size"
                                | "polling_enabled"
                                | "polling_interval_minutes"
                                | "desktop_notifications"
                                | "minimize_to_tray"
                                | "hide_nexus_hidden_mods"
                        )
                    )
                {
                    return Err(bad());
                }
                if name == "author_records"
                    && matches!(row[1].as_str(), Some("readmeTrust" | "sync"))
                {
                    return Err(bad());
                }
                let values = row
                    .iter()
                    .map(|value| match value {
                        Value::Null => Ok(SqlValue::Null),
                        Value::String(s) => Ok(SqlValue::Text(s.clone())),
                        Value::Number(n) => Ok(SqlValue::Integer(n.as_i64().ok_or_else(bad)?)),
                        _ => Err(bad()),
                    })
                    .collect::<Result<Vec<_>, AppError>>()?;
                insert.execute(params_from_iter(values))?;
            }
        }
        tx.execute(
            "DELETE FROM author_records WHERE author=? AND kind='readmeTrust'",
            [owner],
        )?;
        tx.commit()?;
        Ok(())
    }
}
