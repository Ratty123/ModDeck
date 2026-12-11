-- ModDeck SQLite schema (version 0001)

CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mods (
    id TEXT PRIMARY KEY,
    game_scoped_id TEXT NOT NULL,
    game_id TEXT NOT NULL,
    game_name TEXT NOT NULL,
    game_domain TEXT NOT NULL,
    name TEXT NOT NULL,
    version TEXT,
    status TEXT NOT NULL,
    affiliation TEXT NOT NULL,
    thumbnail_url TEXT,
    adult_content INTEGER NOT NULL DEFAULT 0,
    category_name TEXT,
    bug_tracker_enabled INTEGER NOT NULL DEFAULT 0,
    open_bug_count INTEGER NOT NULL DEFAULT 0,
    downloads INTEGER NOT NULL DEFAULT 0,
    unique_downloads INTEGER NOT NULL DEFAULT 0,
    endorsements INTEGER NOT NULL DEFAULT 0,
    comment_count INTEGER NOT NULL DEFAULT 0,
    seen_comment_count INTEGER NOT NULL DEFAULT 0,
    file_count INTEGER NOT NULL DEFAULT 0,
    quarantined_file_count INTEGER NOT NULL DEFAULT 0,
    media_count INTEGER NOT NULL DEFAULT 0,
    pending_media_count INTEGER NOT NULL DEFAULT 0,
    article_count INTEGER NOT NULL DEFAULT 0,
    discussion_count INTEGER NOT NULL DEFAULT 0,
    summary TEXT,
    updated_at TEXT,
    synced_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mods_game_domain ON mods(game_domain);

CREATE TABLE IF NOT EXISTS mod_preferences (
    mod_id TEXT PRIMARY KEY,
    pinned INTEGER NOT NULL DEFAULT 0,
    hidden INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS stat_snapshots (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mod_id TEXT NOT NULL,
    snapshot_date TEXT NOT NULL,
    downloads INTEGER NOT NULL,
    unique_downloads INTEGER NOT NULL,
    endorsements INTEGER NOT NULL,
    comment_count INTEGER NOT NULL,
    open_bug_count INTEGER NOT NULL,
    captured_at TEXT NOT NULL,
    UNIQUE(mod_id, snapshot_date)
);

CREATE INDEX IF NOT EXISTS idx_stat_snapshots_mod_date ON stat_snapshots(mod_id, snapshot_date);

CREATE TABLE IF NOT EXISTS bug_read_state (
    bug_id TEXT PRIMARY KEY,
    last_seen_activity_at TEXT NOT NULL,
    seen_reply_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS reply_templates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS description_drafts (
    mod_id TEXT PRIMARY KEY,
    summary TEXT,
    description TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS description_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mod_id TEXT NOT NULL,
    summary TEXT,
    description TEXT,
    published_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_description_history_mod ON description_history(mod_id, published_at DESC);

CREATE TABLE IF NOT EXISTS reusable_blocks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    slug TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS upload_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    mod_id TEXT NOT NULL,
    mod_name TEXT NOT NULL,
    file_id TEXT,
    file_name TEXT NOT NULL,
    version TEXT NOT NULL,
    file_category TEXT NOT NULL,
    archive_filename TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    md5_hex TEXT,
    upload_id TEXT,
    is_new_version INTEGER NOT NULL,
    changelog_posted INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    error_message TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS write_audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    method TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    mod_id TEXT,
    summary TEXT NOT NULL,
    status_code INTEGER,
    success INTEGER NOT NULL,
    result_message TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_write_audit_log_created ON write_audit_log(created_at DESC);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
