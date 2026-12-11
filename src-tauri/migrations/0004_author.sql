-- Keep personal records separate from Nexus data, scoped to the signed-in author.
CREATE TABLE author_records (
    author INTEGER NOT NULL,
    kind TEXT NOT NULL,
    item TEXT NOT NULL,
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    PRIMARY KEY(author, kind, item)
);

ALTER TABLE description_drafts ADD COLUMN base_summary TEXT;
ALTER TABLE description_drafts ADD COLUMN base_description TEXT;
ALTER TABLE description_history ADD COLUMN previous_summary TEXT;
ALTER TABLE description_history ADD COLUMN previous_description TEXT;
ALTER TABLE description_history ADD COLUMN change_note TEXT;

CREATE TABLE bug_index (
    author INTEGER NOT NULL,
    id TEXT NOT NULL,
    mod_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    activity TEXT NOT NULL,
    replies_count INTEGER NOT NULL,
    report TEXT NOT NULL CHECK(json_valid(report)),
    replies TEXT,
    PRIMARY KEY(author, id)
);
CREATE TABLE activity (
    id INTEGER PRIMARY KEY,
    author INTEGER NOT NULL,
    mod_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    message TEXT NOT NULL,
    bug_id TEXT,
    created_at TEXT NOT NULL,
    seen INTEGER NOT NULL DEFAULT 0,
    dismissed INTEGER NOT NULL DEFAULT 0,
    snoozed_until INTEGER NOT NULL DEFAULT 0,
    notified INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX activity_by_author ON activity(author, id);
CREATE TABLE release_steps (
    author INTEGER NOT NULL,
    step_id TEXT NOT NULL,
    upload_id TEXT NOT NULL,
    md5 TEXT NOT NULL,
    phase TEXT NOT NULL,
    created_id TEXT,
    PRIMARY KEY(author, step_id)
);
