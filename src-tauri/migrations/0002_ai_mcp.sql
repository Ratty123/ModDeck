-- ModDeck SQLite schema (version 0002: AI assistant & MCP approval queue)

CREATE TABLE IF NOT EXISTS pending_ai_actions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL,
    action_type TEXT NOT NULL,
    mod_id TEXT,
    target_label TEXT NOT NULL,
    endpoint TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    reason TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL,
    resolved_at TEXT,
    result_message TEXT
);

CREATE INDEX IF NOT EXISTS idx_pending_ai_actions_status
    ON pending_ai_actions(status, created_at DESC);
