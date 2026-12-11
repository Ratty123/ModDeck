use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;
use crate::nexus::models::TeamModRaw;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardMod {
    pub id: String,
    pub game_scoped_id: String,
    pub game_id: String,
    pub game_name: String,
    pub game_domain: String,
    pub name: String,
    pub version: Option<String>,
    pub status: String,
    pub affiliation: String,
    pub thumbnail_url: Option<String>,
    pub adult_content: bool,
    pub category_name: Option<String>,
    pub bug_tracker_enabled: bool,
    pub open_bug_count: u64,
    pub downloads: u64,
    pub unique_downloads: u64,
    pub endorsements: u64,
    pub comment_count: u64,
    pub seen_comment_count: u64,
    pub new_comment_count: u64,
    pub file_count: u64,
    pub quarantined_file_count: u64,
    pub media_count: u64,
    pub pending_media_count: u64,
    pub article_count: u64,
    pub discussion_count: u64,
    pub summary: Option<String>,
    pub updated_at: Option<String>,
    pub synced_at: String,
    pub pinned: bool,
    pub hidden: bool,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentAlert {
    pub mod_id: String,
    pub mod_name: String,
    pub game_domain: String,
    pub game_scoped_id: String,
    pub new_comments: u64,
}

impl Database {
    /// Upserts synced mods from `/team-mods` and returns mods with newly increased `comment_count`.
    /// On a mod's very first insert, `seen_comment_count` is initialized to `comment_count` so
    /// existing historical comments do not trigger false alerts.
    pub fn upsert_team_mods(&self, mods: &[TeamModRaw]) -> Result<Vec<CommentAlert>, AppError> {
        self.sync_portfolio(0, mods)
    }

    pub fn sync_portfolio(
        &self,
        author: u64,
        mods: &[TeamModRaw],
    ) -> Result<Vec<CommentAlert>, AppError> {
        use super::activity::{preferences, push};
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let now = chrono::Utc::now().to_rfc3339();
        let mut alerts = Vec::new();
        let prefs = preferences(&tx, author)?;

        for item in mods {
            let m = &item.mod_item;
            let existing=tx.query_row(
                "SELECT comment_count,seen_comment_count,downloads,quarantined_file_count,pending_media_count,file_count,status FROM mods WHERE id=?",
                [&m.id],|r|Ok((r.get::<_,u64>(0)?,r.get::<_,u64>(1)?,r.get::<_,u64>(2)?,r.get::<_,u64>(3)?,r.get::<_,u64>(4)?,r.get::<_,u64>(5)?,r.get::<_,String>(6)?))).optional()?;
            let mut seen_count = item.comment_count;
            if let Some((last, seen, downloads, quarantine, media, files, status)) = existing {
                seen_count = seen.min(item.comment_count);
                if item.comment_count > last {
                    let delta = item.comment_count - last;
                    alerts.push(CommentAlert {
                        mod_id: m.id.clone(),
                        mod_name: m.name.clone(),
                        game_domain: m.game.domain_name.clone(),
                        game_scoped_id: m.game_scoped_id.clone(),
                        new_comments: delta,
                    });
                    push(
                        &tx,
                        author,
                        &m.id,
                        "comment",
                        &format!("{delta} new comment(s)"),
                        None,
                    )?;
                }
                for (kind, label, old, current) in [
                    (
                        "quarantine",
                        "Quarantined files",
                        quarantine,
                        item.quarantined_file_count,
                    ),
                    ("media", "Pending media", media, item.pending_media_count),
                    ("file", "Files", files, item.file_count),
                ] {
                    if old != current {
                        push(
                            &tx,
                            author,
                            &m.id,
                            kind,
                            &format!("{label} changed from {old} to {current}"),
                            None,
                        )?;
                    }
                }
                if status != m.status {
                    push(
                        &tx,
                        author,
                        &m.id,
                        "file",
                        &format!("Status changed from {status} to {}", m.status),
                        None,
                    )?;
                }
                let step = prefs.milestones.get(&m.id).copied().unwrap_or(1000);
                if step > 0 && item.stats.downloads / step > downloads / step {
                    push(
                        &tx,
                        author,
                        &m.id,
                        "milestone",
                        &format!("Passed {} downloads", item.stats.downloads / step * step),
                        None,
                    )?;
                }
            }

            let cat_name = item.category.as_ref().map(|c| c.name.clone());
            tx.execute(
                "INSERT INTO mods (
                    id, game_scoped_id, game_id, game_name, game_domain, name,
                    status, affiliation, thumbnail_url, adult_content, category_name,
                    bug_tracker_enabled, open_bug_count, downloads, unique_downloads,
                    endorsements, comment_count, seen_comment_count, file_count,
                    quarantined_file_count, media_count, pending_media_count,
                    article_count, discussion_count, updated_at, synced_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8, ?9, ?10, ?11,
                    ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19,
                    ?20, ?21, ?22,
                    ?23, ?24, ?25, ?26
                )
                ON CONFLICT(id) DO UPDATE SET
                    game_scoped_id = excluded.game_scoped_id,
                    game_id = excluded.game_id,
                    game_name = excluded.game_name,
                    game_domain = excluded.game_domain,
                    name = excluded.name,
                    status = excluded.status,
                    affiliation = excluded.affiliation,
                    thumbnail_url = excluded.thumbnail_url,
                    adult_content = excluded.adult_content,
                    category_name = excluded.category_name,
                    bug_tracker_enabled = excluded.bug_tracker_enabled,
                    open_bug_count = excluded.open_bug_count,
                    downloads = excluded.downloads,
                    unique_downloads = excluded.unique_downloads,
                    endorsements = excluded.endorsements,
                    comment_count = excluded.comment_count,
                    file_count = excluded.file_count,
                    quarantined_file_count = excluded.quarantined_file_count,
                    media_count = excluded.media_count,
                    pending_media_count = excluded.pending_media_count,
                    article_count = excluded.article_count,
                    discussion_count = excluded.discussion_count,
                    updated_at = excluded.updated_at,
                    synced_at = excluded.synced_at",
                params![
                    m.id,
                    m.game_scoped_id,
                    m.game.id,
                    m.game.name,
                    m.game.domain_name,
                    m.name,
                    m.status,
                    item.affiliation,
                    m.thumbnail_url,
                    i32::from(m.adult_content.unwrap_or(false)),
                    cat_name,
                    i32::from(item.bug_tracker_enabled()),
                    item.open_bug_count as i64,
                    item.stats.downloads as i64,
                    item.stats.unique_downloads as i64,
                    item.stats.endorsements as i64,
                    item.comment_count as i64,
                    seen_count as i64,
                    item.file_count as i64,
                    item.quarantined_file_count as i64,
                    item.media_count as i64,
                    item.pending_media_count as i64,
                    item.article_count as i64,
                    item.discussion_count as i64,
                    item.updated_at,
                    now
                ],
            )?;

            tx.execute(
                "INSERT OR IGNORE INTO mod_preferences (mod_id, pinned, hidden, sort_order)
                 VALUES (?1, 0, 0, 0)",
                [&m.id],
            )?;
        }

        tx.commit()?;
        Ok(alerts)
    }

    pub fn update_mod_summary_and_version(
        &self,
        mod_id: &str,
        summary: Option<&str>,
        version: Option<&str>,
    ) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE mods
             SET summary = COALESCE(?2, summary),
                 version = COALESCE(?3, version)
             WHERE id = ?1",
            params![mod_id, summary, version],
        )?;
        Ok(())
    }

    pub fn get_dashboard_mods(&self) -> Result<Vec<DashboardMod>, AppError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT
                m.id, m.game_scoped_id, m.game_id, m.game_name, m.game_domain, m.name,
                m.version, m.status, m.affiliation, m.thumbnail_url, m.adult_content,
                m.category_name, m.bug_tracker_enabled, m.open_bug_count, m.downloads,
                m.unique_downloads, m.endorsements, m.comment_count, m.seen_comment_count,
                m.file_count, m.quarantined_file_count, m.media_count, m.pending_media_count,
                m.article_count, m.discussion_count, m.summary, m.updated_at, m.synced_at,
                COALESCE(p.pinned, 0), COALESCE(p.hidden, 0), COALESCE(p.sort_order, 0)
             FROM mods m
             LEFT JOIN mod_preferences p ON p.mod_id = m.id
             ORDER BY COALESCE(p.pinned, 0) DESC, COALESCE(p.sort_order, 0) ASC, m.name COLLATE NOCASE ASC",
        )?;

        let rows = stmt.query_map([], |r| {
            let comment_count = r.get::<_, i64>(17)?.max(0) as u64;
            let seen_comment_count = r.get::<_, i64>(18)?.max(0) as u64;
            let new_comment_count = comment_count.saturating_sub(seen_comment_count);
            Ok(DashboardMod {
                id: r.get(0)?,
                game_scoped_id: r.get(1)?,
                game_id: r.get(2)?,
                game_name: r.get(3)?,
                game_domain: r.get(4)?,
                name: r.get(5)?,
                version: r.get(6)?,
                status: r.get(7)?,
                affiliation: r.get(8)?,
                thumbnail_url: r.get(9)?,
                adult_content: r.get::<_, i32>(10)? != 0,
                category_name: r.get(11)?,
                bug_tracker_enabled: r.get::<_, i32>(12)? != 0,
                open_bug_count: r.get::<_, i64>(13)?.max(0) as u64,
                downloads: r.get::<_, i64>(14)?.max(0) as u64,
                unique_downloads: r.get::<_, i64>(15)?.max(0) as u64,
                endorsements: r.get::<_, i64>(16)?.max(0) as u64,
                comment_count,
                seen_comment_count,
                new_comment_count,
                file_count: r.get::<_, i64>(19)?.max(0) as u64,
                quarantined_file_count: r.get::<_, i64>(20)?.max(0) as u64,
                media_count: r.get::<_, i64>(21)?.max(0) as u64,
                pending_media_count: r.get::<_, i64>(22)?.max(0) as u64,
                article_count: r.get::<_, i64>(23)?.max(0) as u64,
                discussion_count: r.get::<_, i64>(24)?.max(0) as u64,
                summary: r.get(25)?,
                updated_at: r.get(26)?,
                synced_at: r.get(27)?,
                pinned: r.get::<_, i32>(28)? != 0,
                hidden: r.get::<_, i32>(29)? != 0,
                sort_order: r.get(30)?,
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn update_mod_preference(
        &self,
        mod_id: &str,
        pinned: Option<bool>,
        hidden: Option<bool>,
        sort_order: Option<i64>,
    ) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO mod_preferences (mod_id, pinned, hidden, sort_order)
             VALUES (?1, COALESCE(?2, 0), COALESCE(?3, 0), COALESCE(?4, 0))
             ON CONFLICT(mod_id) DO UPDATE SET
                pinned = COALESCE(?2, pinned),
                hidden = COALESCE(?3, hidden),
                sort_order = COALESCE(?4, sort_order)",
            params![
                mod_id,
                pinned.map(i32::from),
                hidden.map(i32::from),
                sort_order
            ],
        )?;
        Ok(())
    }

    pub fn mark_comments_seen(&self, mod_id: &str) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE mods SET seen_comment_count = comment_count WHERE id = ?1",
            [mod_id],
        )?;
        Ok(())
    }
}
