use super::Database;
use crate::{
    error::AppError,
    nexus::models::{ModBug, ModBugReply},
};
use chrono::{DateTime, Local, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct Event {
    pub id: i64,
    pub mod_id: String,
    pub kind: String,
    pub message: String,
    pub bug_id: Option<String>,
    pub created_at: String,
    pub seen: bool,
    pub dismissed: bool,
    pub snoozed_until: i64,
    pub notified: bool,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub muted: HashMap<String, Vec<String>>,
    pub milestones: HashMap<String, u64>,
    pub quiet_start: String,
    pub quiet_end: String,
    pub frequency: String,
}

pub fn preferences(conn: &Connection, author: u64) -> Result<Preferences, AppError> {
    let s:Option<String>=conn.query_row("SELECT payload FROM author_records WHERE author=? AND kind='alerts' AND item='settings'",[author],|r|r.get(0)).optional()?;
    Ok(s.and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

pub fn push(
    conn: &Connection,
    author: u64,
    mod_id: &str,
    kind: &str,
    message: &str,
    bug: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO activity(author,mod_id,kind,message,bug_id,created_at) VALUES(?,?,?,?,?,?)",
        params![author, mod_id, kind, message, bug, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

pub fn quiet(start: &str, end: &str, now: &str) -> bool {
    if start.is_empty() || end.is_empty() || start == end {
        return false;
    }
    if start < end {
        now >= start && now < end
    } else {
        now >= start || now < end
    }
}

impl Database {
    pub fn bug_watermark(&self, owner: u64) -> Result<Option<String>, AppError> {
        let conn = self.lock()?;
        Ok(conn.query_row("SELECT json_extract(payload,'$') FROM author_records WHERE author=? AND kind='sync' AND item='watermark'",[owner],|r|r.get(0)).optional()?)
    }
    pub fn seen_activity(
        &self,
        owner: u64,
        mod_id: &str,
        bug: Option<&str>,
    ) -> Result<(), AppError> {
        self.lock()?.execute(
            "UPDATE activity SET seen=1,notified=1 WHERE author=?1 AND mod_id=?2
            AND ((?3 IS NULL AND kind='comment') OR (bug_id=?3 AND kind IN ('bug','reply')))",
            params![owner, mod_id, bug],
        )?;
        Ok(())
    }

    pub fn events(&self, owner: u64) -> Result<Vec<Event>, AppError> {
        let conn = self.lock()?;
        let mut stmt=conn.prepare("SELECT id,mod_id,kind,message,bug_id,created_at,seen,dismissed,snoozed_until,notified FROM activity WHERE author=? ORDER BY id DESC")?;
        let rows = stmt.query_map([owner], |r| {
            Ok(Event {
                id: r.get(0)?,
                mod_id: r.get(1)?,
                kind: r.get(2)?,
                message: r.get(3)?,
                bug_id: r.get(4)?,
                created_at: r.get(5)?,
                seen: r.get(6)?,
                dismissed: r.get(7)?,
                snoozed_until: r.get(8)?,
                notified: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The first complete inbox scan establishes the baseline without replaying old reports.
    pub fn index_bugs(&self, owner: u64, bugs: &[ModBug], complete: bool) -> Result<(), AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let ready:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM author_records WHERE author=? AND kind='sync' AND item='bugs')",[owner],|r|r.get(0))?;
        for b in bugs {
            let prev = tx
                .query_row(
                    "SELECT replies_count,activity FROM bug_index WHERE author=? AND id=?",
                    params![owner, b.id],
                    |r| Ok((r.get::<_, u64>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?;
            let mid = b.mod_id.as_deref().unwrap_or(&b.mod_info.id);
            if let Some((count, last)) = prev {
                if last > b.last_activity_at {
                    continue;
                }
                if b.reply_count > count {
                    push(
                        &tx,
                        owner,
                        mid,
                        "reply",
                        &format!(
                            "{} new replies on #{} · {}",
                            b.reply_count - count,
                            b.id,
                            b.title
                        ),
                        Some(&b.id),
                    )?;
                }
            } else if ready {
                push(
                    &tx,
                    owner,
                    mid,
                    "bug",
                    &format!("New report #{} · {}", b.id, b.title),
                    Some(&b.id),
                )?;
            }
            tx.execute("INSERT INTO bug_index(author,id,mod_id,created_at,activity,replies_count,report)
                VALUES(?,?,?,?,?,?,?) ON CONFLICT(author,id) DO UPDATE SET
                replies=CASE WHEN activity=excluded.activity AND replies_count=excluded.replies_count THEN replies ELSE NULL END,
                report=excluded.report,activity=excluded.activity,replies_count=excluded.replies_count",
                params![owner,b.id,mid,b.created_at,b.last_activity_at,b.reply_count,serde_json::to_string(b).map_err(|e|AppError::Parse(e.to_string()))?])?;
        }
        if complete {
            // Partial, per-mod reads must not advance the global poll watermark.
            if let Some(latest) = bugs.iter().map(|b| &b.last_activity_at).max() {
                tx.execute(
                    "INSERT OR REPLACE INTO author_records VALUES(?,'sync','watermark',?)",
                    params![owner, serde_json::json!(latest).to_string()],
                )?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO author_records VALUES(?,'sync','bugs',?)",
                params![
                    owner,
                    serde_json::json!(Utc::now().to_rfc3339()).to_string()
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn cached_replies(
        &self,
        owner: u64,
        b: &ModBug,
    ) -> Result<Option<Vec<ModBugReply>>, AppError> {
        let conn = self.lock()?;
        let value:Option<String>=conn.query_row("SELECT replies FROM bug_index WHERE author=? AND id=? AND activity=? AND replies IS NOT NULL",params![owner,b.id,b.last_activity_at],|r|r.get(0)).optional()?;
        Ok(value.and_then(|s| serde_json::from_str(&s).ok()))
    }
    pub fn cache_replies(
        &self,
        owner: u64,
        b: &ModBug,
        replies: &[ModBugReply],
    ) -> Result<(), AppError> {
        self.lock()?.execute(
            "UPDATE bug_index SET replies=? WHERE author=? AND id=? AND activity=?",
            params![
                serde_json::json!(replies).to_string(),
                owner,
                b.id,
                b.last_activity_at
            ],
        )?;
        Ok(())
    }

    pub fn due_reminders(&self, owner: u64) -> Result<usize, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let tasks = {
            let mut stmt=tx.prepare("SELECT item,json_extract(payload,'$.modId'),json_extract(payload,'$.title'),json_extract(payload,'$.bugId') FROM author_records
              WHERE author=? AND kind='tasks' AND json_extract(payload,'$.due')<=?
              AND NOT json_extract(payload,'$.done') AND NOT COALESCE(json_extract(payload,'$.fired'),0)")?;
            let rows = stmt.query_map(params![owner, Utc::now().timestamp_millis()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for (key, mid, title, bug) in &tasks {
            push(&tx, owner, mid, "reminder", title, bug.as_deref())?;
            tx.execute("UPDATE author_records SET payload=json_set(payload,'$.fired',json('true')) WHERE author=? AND kind='tasks' AND item=?",params![owner,key])?;
        }
        tx.commit()?;
        Ok(tasks.len())
    }

    pub fn notifications(
        &self,
        owner: u64,
        enabled: bool,
        now: DateTime<Local>,
    ) -> Result<Option<String>, AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let prefs = preferences(&tx, owner)?;
        let clock = now.format("%H:%M").to_string();
        let period = match prefs.frequency.as_str() {
            "daily" => now.format("%Y-%m-%d").to_string(),
            "weekly" => now.format("%G-%V").to_string(),
            _ => String::new(),
        };
        let last:Option<String>=tx.query_row("SELECT json_extract(payload,'$') FROM author_records WHERE author=? AND kind='sync' AND item='digest'",[owner],|r|r.get(0)).optional()?;
        let digest = !period.is_empty();
        let defer = quiet(&prefs.quiet_start, &prefs.quiet_end, &clock)
            || (digest && (clock.as_str() < "09:00" || Some(&period) == last.as_ref()));
        let mut items = Vec::new();
        {
            let mut stmt=tx.prepare("SELECT a.id,a.mod_id,a.kind,a.message,COALESCE(m.name,'ModDeck') FROM activity a LEFT JOIN mods m ON a.mod_id=m.id WHERE a.author=? AND a.notified=0 AND a.seen=0 AND a.dismissed=0 AND a.snoozed_until<=?")?;
            let rows = stmt.query_map(params![owner, now.timestamp_millis()], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                ))
            })?;
            for row in rows {
                let (id, mid, kind, message, name) = row?;
                let muted = prefs
                    .muted
                    .get(&mid)
                    .is_some_and(|kinds| kinds.contains(&kind));
                if enabled && !muted {
                    if defer {
                        continue;
                    }
                    items.push((kind, format!("{name} · {message}")));
                }
                tx.execute("UPDATE activity SET notified=1 WHERE id=?", [id])?;
            }
        }
        if digest && !items.is_empty() {
            tx.execute(
                "INSERT OR REPLACE INTO author_records VALUES(?,'sync','digest',?)",
                params![owner, serde_json::json!(period).to_string()],
            )?;
        }
        tx.commit()?;
        if items.is_empty() {
            return Ok(None);
        }
        if items.len() == 1 && !digest {
            return Ok(Some(items.remove(0).1));
        }
        let mut counts = std::collections::BTreeMap::new();
        for (kind, _) in items {
            *counts.entry(kind).or_insert(0) += 1;
        }
        Ok(Some(format!(
            "{} activity · {}",
            if digest { &prefs.frequency } else { "New" },
            counts
                .into_iter()
                .map(|(k, n)| format!("{k} {n}"))
                .collect::<Vec<_>>()
                .join(" · ")
        )))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;
    #[test]
    fn reminders_mutes_and_digests_are_durable() {
        let db = Database::open_in_memory().unwrap();
        let now = Local.with_ymd_and_hms(2026, 1, 6, 12, 30, 0).unwrap();
        {
            let conn = db.lock().unwrap();
            let prefs = json!({"muted":{"a":["comment"]},"frequency":"daily","quietStart":"20:00","quietEnd":"07:00"});
            conn.execute(
                "INSERT INTO author_records VALUES(1,'alerts','settings',?)",
                [prefs.to_string()],
            )
            .unwrap();
            let task = json!({"title":"Test","modId":"a","due":1,"done":false});
            conn.execute(
                "INSERT INTO author_records VALUES(1,'tasks','test',?)",
                [task.to_string()],
            )
            .unwrap();
            push(&conn, 1, "a", "comment", "Comment", None).unwrap();
        }
        assert_eq!(db.due_reminders(1).unwrap(), 1);
        assert_eq!(db.due_reminders(1).unwrap(), 0);
        let message = db.notifications(1, true, now).unwrap().unwrap();
        assert!(message.contains("reminder 1"));
        assert!(!message.contains("comment"));
        push(&db.lock().unwrap(), 1, "a", "reply", "Reply", Some("b")).unwrap();
        assert!(db.notifications(1, true, now).unwrap().is_none());
        assert!(db
            .notifications(1, true, now + chrono::Duration::days(1))
            .unwrap()
            .is_some());
        db.seen_activity(1, "a", Some("b")).unwrap();
        assert!(db.events(1).unwrap()[0].seen);
    }
}
