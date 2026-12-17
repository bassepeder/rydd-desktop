use rusqlite::{Connection, TransactionBehavior};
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

#[derive(Debug)]
pub enum OpenError {
    Newer,
    Sqlite(rusqlite::Error),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            OpenError::Newer => write!(f, "the database is from a newer version of Rydd"),
            OpenError::Sqlite(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<rusqlite::Error> for OpenError {
    fn from(e: rusqlite::Error) -> Self {
        OpenError::Sqlite(e)
    }
}

pub fn open(path: &Path) -> Result<Connection, OpenError> {
    let conn = Connection::open(path)?;
    if version(&conn)? > migrations().len() {
        return Err(OpenError::Newer);
    }
    conn.pragma_update(None, "journal_mode", "WAL")?;
    Ok(prepare(conn)?)
}

pub fn in_memory() -> rusqlite::Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn migrations() -> [String; 4] {
    [SCHEMA.to_string(), sync_schema(), LOCAL.to_string(), ISSUES.to_string()]
}

fn version(conn: &Connection) -> rusqlite::Result<usize> {
    conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).map(|v| v as usize)
}

fn prepare(mut conn: Connection) -> rusqlite::Result<Connection> {
    conn.pragma_update(None, "foreign_keys", true)?;
    let migrations = migrations();
    if version(&conn)? < migrations.len() {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // read again, another program can have updated it while this one waited
        for (i, sql) in migrations.iter().enumerate().skip(version(&tx)?) {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", i as i64 + 1)?;
        }
        tx.commit()?;
    }
    Ok(conn)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::store::Store;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    pub(crate) struct TempDb(pub PathBuf);

    impl TempDb {
        pub(crate) fn new() -> TempDb {
            TempDb(std::env::temp_dir().join(format!("rydd-test-{}.db", crate::model::new_uid())))
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            for end in ["", "-wal", "-shm"] {
                let _ = std::fs::remove_file(format!("{}{end}", self.0.display()));
            }
        }
    }

    #[test]
    fn a_database_from_a_newer_version_is_refused_and_left_alone() {
        let file = TempDb::new();
        drop(open(&file.0).unwrap());
        let newer = migrations().len() as i64 + 1;
        let conn = Connection::open(&file.0).unwrap();
        conn.pragma_update(None, "user_version", newer).unwrap();
        assert!(matches!(Store::open(&file.0), Err(OpenError::Newer)));
        assert_eq!(conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0)).unwrap(), newer);
    }

    #[test]
    fn two_programs_can_update_an_old_database_at_once() {
        let file = TempDb::new();
        let conn = Connection::open(&file.0).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        conn.execute_batch(&migrations()[0]).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| open(&file.0).unwrap());
            }
        });
        assert_eq!(version(&conn).unwrap(), migrations().len());
    }

    #[test]
    fn a_write_waits_for_the_other_program() {
        let file = TempDb::new();
        let mut app = Store::open(&file.0).unwrap();
        let other = open(&file.0).unwrap();
        other.execute_batch("BEGIN IMMEDIATE").unwrap();
        let start = Instant::now();
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                other.execute_batch("COMMIT").unwrap();
            });
            app.record(|s| s.add_area("Home")).unwrap();
        });
        assert!(start.elapsed() >= Duration::from_millis(200));
    }
}
