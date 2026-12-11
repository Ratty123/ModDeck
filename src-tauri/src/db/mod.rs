pub mod activity;
pub mod ai_repo;
pub mod audit_repo;
pub mod backup;
pub mod bugs_repo;
pub mod editor_repo;
pub mod mods_repo;
pub mod stats_repo;
pub mod uploads_repo;

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;

use crate::error::AppError;

const MIGRATION_0001: &str = include_str!("../../migrations/0001_init.sql");
const MIGRATION_0002: &str = include_str!("../../migrations/0002_ai_mcp.sql");
const MIGRATION_0003: &str = include_str!("../../migrations/0003_branded_theme.sql");

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AppError::Database(e.to_string()))?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.run_migrations()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.run_migrations()?;
        Ok(db)
    }

    fn run_migrations(&self) -> Result<(), AppError> {
        let conn = self.lock()?;
        conn.execute_batch(MIGRATION_0001)?;
        let applied_v1: i64 = conn.query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 1",
            [],
            |r| r.get(0),
        )?;
        if applied_v1 == 0 {
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (1, ?1)",
                [chrono::Utc::now().to_rfc3339()],
            )?;
        }

        let applied_v2: i64 = conn.query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 2",
            [],
            |r| r.get(0),
        )?;
        if applied_v2 == 0 {
            conn.execute_batch(MIGRATION_0002)?;
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (2, ?1)",
                [chrono::Utc::now().to_rfc3339()],
            )?;
        }

        let applied_v3: i64 = conn.query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 3",
            [],
            |r| r.get(0),
        )?;
        if applied_v3 == 0 {
            conn.execute_batch(MIGRATION_0003)?;
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (3, ?1)",
                [chrono::Utc::now().to_rfc3339()],
            )?;
        }
        if !conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version=4)",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(include_str!("../../migrations/0004_author.sql"))?;
            tx.execute(
                "INSERT INTO schema_migrations VALUES(4, ?1)",
                [chrono::Utc::now().to_rfc3339()],
            )?;
            tx.commit()?;
        }
        Ok(())
    }

    pub(crate) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, AppError> {
        self.conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".into()))
    }
}
