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

const MIGRATIONS: &[&str] = &[SCHEMA];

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
    let tx = conn.transaction()?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
    }
    tx.commit()?;
    Ok(conn)
}
