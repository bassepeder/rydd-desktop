use rusqlite::Connection;
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE areas (
    uid TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    sort_order REAL NOT NULL DEFAULT 0,
    collapsed INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE projects (
    uid TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    area TEXT REFERENCES areas(uid) ON DELETE SET NULL ON UPDATE CASCADE,
    start TEXT NOT NULL DEFAULT 'ANYTIME',
    start_date TEXT,
    deadline TEXT,
    status TEXT NOT NULL DEFAULT 'OPEN',
    completed_at INTEGER,
    trashed_at INTEGER,
    sort_order REAL NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX projects_area ON projects (area);
CREATE TABLE headings (
    uid TEXT PRIMARY KEY NOT NULL,
    project TEXT NOT NULL REFERENCES projects(uid) ON DELETE CASCADE ON UPDATE CASCADE,
    title TEXT NOT NULL DEFAULT '',
    sort_order REAL NOT NULL DEFAULT 0
);
CREATE INDEX headings_project ON headings (project);
CREATE TABLE tasks (
    uid TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    start TEXT NOT NULL DEFAULT 'INBOX',
    start_date TEXT,
    evening INTEGER NOT NULL DEFAULT 0,
    deadline TEXT,
    project TEXT REFERENCES projects(uid) ON DELETE CASCADE ON UPDATE CASCADE,
    heading TEXT REFERENCES headings(uid) ON DELETE SET NULL ON UPDATE CASCADE,
    area TEXT REFERENCES areas(uid) ON DELETE SET NULL ON UPDATE CASCADE,
    status TEXT NOT NULL DEFAULT 'OPEN',
    completed_at INTEGER,
    trashed_at INTEGER,
    sort_order REAL NOT NULL DEFAULT 0,
    today_order REAL NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);
CREATE INDEX tasks_status ON tasks (status);
CREATE INDEX tasks_project ON tasks (project);
CREATE INDEX tasks_area ON tasks (area);
CREATE TABLE checklist (
    uid TEXT PRIMARY KEY NOT NULL,
    task TEXT NOT NULL REFERENCES tasks(uid) ON DELETE CASCADE ON UPDATE CASCADE,
    title TEXT NOT NULL DEFAULT '',
    done INTEGER NOT NULL DEFAULT 0,
    sort_order REAL NOT NULL DEFAULT 0
);
CREATE INDEX checklist_task ON checklist (task);
CREATE TABLE tags (
    uid TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL UNIQUE COLLATE NOCASE,
    sort_order REAL NOT NULL DEFAULT 0
);
CREATE TABLE task_tags (
    task TEXT NOT NULL REFERENCES tasks(uid) ON DELETE CASCADE ON UPDATE CASCADE,
    tag TEXT NOT NULL REFERENCES tags(uid) ON DELETE CASCADE ON UPDATE CASCADE,
    PRIMARY KEY (task, tag)
);
CREATE INDEX task_tags_tag ON task_tags (tag);
CREATE TABLE settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
";

const NOW: &str = "CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)";

pub const SYNCED: [(&str, &str); 6] = [
    ("areas", "area"),
    ("projects", "project"),
    ("headings", "heading"),
    ("tasks", "task"),
    ("checklist", "checklist"),
    ("tags", "tag"),
];

// -1 marks a row made here, sync writes the other device's updated_at as it is, even 0
fn sync_schema() -> String {
    let mut sql = String::from(
        "ALTER TABLE tasks ADD COLUMN reminder TEXT;
         ALTER TABLE tasks ADD COLUMN repeat TEXT;
         ALTER TABLE tasks ADD COLUMN repeated_from TEXT;
         ALTER TABLE task_tags ADD COLUMN updated_at INTEGER NOT NULL DEFAULT -1;
         CREATE TABLE tombstones (kind TEXT NOT NULL, uid TEXT NOT NULL, deleted_at INTEGER NOT NULL, PRIMARY KEY (kind, uid));",
    );
    for (table, kind) in SYNCED {
        sql += &format!(
            "ALTER TABLE {table} ADD COLUMN updated_at INTEGER NOT NULL DEFAULT -1;
             UPDATE {table} SET updated_at = {NOW};
             CREATE TRIGGER sync_{table}_inserted AFTER INSERT ON {table} BEGIN
                 UPDATE {table} SET updated_at = {NOW} WHERE uid = NEW.uid AND NEW.updated_at = -1;
                 DELETE FROM tombstones WHERE kind = '{kind}' AND uid = NEW.uid;
             END;
             CREATE TRIGGER sync_{table}_updated AFTER UPDATE ON {table} WHEN NEW.updated_at = OLD.updated_at BEGIN
                 UPDATE {table} SET updated_at = {NOW} WHERE uid = NEW.uid;
             END;
             CREATE TRIGGER sync_{table}_deleted AFTER DELETE ON {table} BEGIN
                 INSERT OR REPLACE INTO tombstones (kind, uid, deleted_at) VALUES ('{kind}', OLD.uid, {NOW});
             END;"
        );
    }
    sql += &format!(
        "UPDATE task_tags SET updated_at = {NOW};
         CREATE TRIGGER sync_task_tags_inserted AFTER INSERT ON task_tags BEGIN
             UPDATE task_tags SET updated_at = {NOW} WHERE task = NEW.task AND tag = NEW.tag AND NEW.updated_at = -1;
             DELETE FROM tombstones WHERE kind = 'link' AND uid = NEW.task || '/' || NEW.tag;
         END;
         CREATE TRIGGER sync_task_tags_deleted AFTER DELETE ON task_tags BEGIN
             INSERT OR REPLACE INTO tombstones (kind, uid, deleted_at) VALUES ('link', OLD.task || '/' || OLD.tag, {NOW});
         END;"
    );
    sql
}

// what has been in a sync file, so only those deletions need to go out
const LOCAL: &str = "
ALTER TABLE areas ADD COLUMN local INTEGER NOT NULL DEFAULT 0;
ALTER TABLE projects ADD COLUMN local INTEGER NOT NULL DEFAULT 0;
ALTER TABLE tasks ADD COLUMN local INTEGER NOT NULL DEFAULT 0;
CREATE TABLE synced (kind TEXT NOT NULL, uid TEXT NOT NULL, PRIMARY KEY (kind, uid));
";

// what GitHub and GitLab last said, only on this device
const ISSUES: &str = "
CREATE TABLE issues (url TEXT PRIMARY KEY NOT NULL, state TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', checked_at INTEGER NOT NULL);
CREATE TABLE issue_imports (url TEXT PRIMARY KEY NOT NULL, imported_at INTEGER NOT NULL);
";

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    prepare(conn)
}

pub fn in_memory() -> rusqlite::Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut conn: Connection) -> rusqlite::Result<Connection> {
    conn.pragma_update(None, "foreign_keys", true)?;
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let migrations = [SCHEMA.to_string(), sync_schema(), LOCAL.to_string(), ISSUES.to_string()];
    let tx = conn.transaction()?;
    for (i, sql) in migrations.iter().enumerate().skip(version as usize) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
    }
    tx.commit()?;
    Ok(conn)
}
