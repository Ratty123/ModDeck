use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;
use crate::nexus::models::TeamModRaw;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatSnapshot {
    pub mod_id: String,
    pub snapshot_date: String,
    pub downloads: u64,
    pub unique_downloads: u64,
    pub endorsements: u64,
    pub comment_count: u64,
    pub open_bug_count: u64,
    pub captured_at: String,
}

impl Database {
    /// Records or updates today's UTC snapshot for each mod.
    pub fn record_daily_snapshots(&self, mods: &[TeamModRaw]) -> Result<(), AppError> {
        let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
        self.record_snapshots_for_date(mods, &today)
    }

    pub fn record_snapshots_for_date(
        &self,
        mods: &[TeamModRaw],
        snapshot_date: &str,
    ) -> Result<(), AppError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let now = chrono::Utc::now().to_rfc3339();

        for item in mods {
            tx.execute(
                "INSERT INTO stat_snapshots (
                    mod_id, snapshot_date, downloads, unique_downloads,
                    endorsements, comment_count, open_bug_count, captured_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(mod_id, snapshot_date) DO UPDATE SET
                    downloads = excluded.downloads,
                    unique_downloads = excluded.unique_downloads,
                    endorsements = excluded.endorsements,
                    comment_count = excluded.comment_count,
                    open_bug_count = excluded.open_bug_count,
                    captured_at = excluded.captured_at",
                params![
                    item.mod_item.id,
                    snapshot_date,
                    item.stats.downloads as i64,
                    item.stats.unique_downloads as i64,
                    item.stats.endorsements as i64,
                    item.comment_count as i64,
                    item.open_bug_count as i64,
                    now
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    /// Returns stat snapshots either for one mod (`Some(mod_id)`) or aggregated across all mods (`None`).
    pub fn get_stat_history(
        &self,
        mod_id: Option<&str>,
        days: Option<u32>,
    ) -> Result<Vec<StatSnapshot>, AppError> {
        let conn = self.lock()?;
        let cutoff = days.map(|d| {
            (chrono::Utc::now() - chrono::Duration::days(i64::from(d)))
                .format("%Y-%m-%d")
                .to_string()
        });

        match mod_id {
            Some(id) => {
                let mut stmt = conn.prepare(
                    "SELECT mod_id, snapshot_date, downloads, unique_downloads,
                            endorsements, comment_count, open_bug_count, captured_at
                     FROM stat_snapshots
                     WHERE mod_id = ?1 AND (?2 IS NULL OR snapshot_date >= ?2)
                     ORDER BY snapshot_date ASC",
                )?;
                let rows = stmt.query_map(params![id, cutoff], |r| {
                    Ok(StatSnapshot {
                        mod_id: r.get(0)?,
                        snapshot_date: r.get(1)?,
                        downloads: r.get::<_, i64>(2)?.max(0) as u64,
                        unique_downloads: r.get::<_, i64>(3)?.max(0) as u64,
                        endorsements: r.get::<_, i64>(4)?.max(0) as u64,
                        comment_count: r.get::<_, i64>(5)?.max(0) as u64,
                        open_bug_count: r.get::<_, i64>(6)?.max(0) as u64,
                        captured_at: r.get(7)?,
                    })
                })?;
                let mut out = Vec::new();
                for r in rows {
                    out.push(r?);
                }
                Ok(out)
            }
            None => {
                let mut stmt = conn.prepare(
                    "SELECT 'all' AS mod_id, snapshot_date,
                            SUM(downloads), SUM(unique_downloads), SUM(endorsements),
                            SUM(comment_count), SUM(open_bug_count), MAX(captured_at)
                     FROM stat_snapshots
                     WHERE (?1 IS NULL OR snapshot_date >= ?1)
                     GROUP BY snapshot_date
                     ORDER BY snapshot_date ASC",
                )?;
                let rows = stmt.query_map(params![cutoff], |r| {
                    Ok(StatSnapshot {
                        mod_id: r.get(0)?,
                        snapshot_date: r.get(1)?,
                        downloads: r.get::<_, i64>(2)?.max(0) as u64,
                        unique_downloads: r.get::<_, i64>(3)?.max(0) as u64,
                        endorsements: r.get::<_, i64>(4)?.max(0) as u64,
                        comment_count: r.get::<_, i64>(5)?.max(0) as u64,
                        open_bug_count: r.get::<_, i64>(6)?.max(0) as u64,
                        captured_at: r.get(7)?,
                    })
                })?;
                let mut out = Vec::new();
                for r in rows {
                    out.push(r?);
                }
                Ok(out)
            }
        }
    }

    pub fn build_stats_csv(&self, mod_id: Option<&str>) -> Result<String, AppError> {
        let rows = self.get_stat_history(mod_id, None)?;
        let mut csv = String::from(
            "mod_id,snapshot_date,downloads,unique_downloads,endorsements,comment_count,open_bug_count,captured_at\n",
        );
        for row in rows {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                csv_escape(&row.mod_id),
                csv_escape(&row.snapshot_date),
                row.downloads,
                row.unique_downloads,
                row.endorsements,
                row.comment_count,
                row.open_bug_count,
                csv_escape(&row.captured_at),
            ));
        }
        Ok(csv)
    }
}

fn csv_escape(val: &str) -> String {
    if val.contains(',') || val.contains('"') || val.contains('\n') {
        format!("\"{}\"", val.replace('"', "\"\""))
    } else {
        val.to_string()
    }
}
