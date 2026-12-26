use crate::db::{self, OpenError};
use crate::model::*;
use crate::repeat::{RepeatRule, derived_uid};
use crate::undo::{self, History};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;

pub type Result<T> = rusqlite::Result<T>;

pub struct Store {
    pub(crate) conn: Connection,
    pub(crate) history: RefCell<History>,
    pub(crate) seen: Cell<i64>,
}

const TASK_COLS: &str = "uid, title, notes, start, start_date, evening, deadline, project, heading, area, \
    status, completed_at, trashed_at, sort_order, today_order, created_at, reminder, repeat, repeated_from";

const PROJECT_COLS: &str =
    "uid, title, notes, area, start, start_date, deadline, status, completed_at, trashed_at, sort_order, created_at, local";

// people can edit the database by hand, and one bad date shouldn't hide every list
pub(crate) fn date(r: &Row, i: usize) -> Result<Option<NaiveDate>> {
    Ok(r.get_ref(i)?.as_str().ok().and_then(|s| s.parse().ok()))
}

pub(crate) fn millis(r: &Row, i: usize) -> Result<Option<i64>> {
    Ok(r.get_ref(i)?.as_i64().ok())
}

fn task_row(r: &Row) -> Result<Task> {
    Ok(Task {
        uid: r.get(0)?,
        title: r.get(1)?,
        notes: r.get(2)?,
        start: Start::parse(&r.get::<_, String>(3)?),
        start_date: date(r, 4)?,
        evening: r.get(5)?,
        deadline: date(r, 6)?,
        project: r.get(7)?,
        heading: r.get(8)?,
        area: r.get(9)?,
        status: Status::parse(&r.get::<_, String>(10)?),
        completed_at: millis(r, 11)?,
        trashed_at: millis(r, 12)?,
        sort_order: r.get(13)?,
        today_order: r.get(14)?,
        created_at: millis(r, 15)?.unwrap_or(0),
        reminder: r.get(16)?,
        repeat: r.get(17)?,
        repeated_from: r.get(18)?,
    })
}

fn project_row(r: &Row) -> Result<Project> {
    Ok(Project {
        uid: r.get(0)?,
        title: r.get(1)?,
        notes: r.get(2)?,
        area: r.get(3)?,
        start: Start::parse(&r.get::<_, String>(4)?),
        start_date: date(r, 5)?,
        deadline: date(r, 6)?,
        status: Status::parse(&r.get::<_, String>(7)?),
        completed_at: millis(r, 8)?,
        trashed_at: millis(r, 9)?,
        sort_order: r.get(10)?,
        created_at: millis(r, 11)?.unwrap_or(0),
        local: r.get(12)?,
    })
}

pub fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

#[derive(Debug, Default, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewTask {
    pub title: String,
    pub notes: String,
    pub when: Option<When>,
    pub deadline: Option<NaiveDate>,
    pub destination: Option<Destination>,
    pub tags: Vec<String>,
    pub checklist: Vec<String>,
    pub order: Option<f64>,
    pub in_today: bool,
    pub reminder: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDetail {
    pub task: Task,
    pub checklist: Vec<ChecklistItem>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub tasks: Vec<Task>,
    pub projects: Vec<Project>,
    pub areas: Vec<Area>,
    pub headings: Vec<Heading>,
    pub tags: Vec<Tag>,
    pub task_tags: HashMap<String, Vec<String>>,
    pub checklist: HashMap<String, (u32, u32)>,
    pub progress: HashMap<String, (u32, u32)>,
    pub issues: HashMap<String, String>,
}

impl Store {
    pub fn open(path: &Path) -> std::result::Result<Store, OpenError> {
        Ok(Store::new(db::open(path)?)?)
    }

    pub fn in_memory() -> Result<Store> {
        Store::new(db::in_memory()?)
    }

    fn new(conn: Connection) -> Result<Store> {
        undo::setup(&conn)?;
        let version = undo::data_version(&conn)?;
        Ok(Store { conn, history: RefCell::new(History::new(version)), seen: Cell::new(version) })
    }

    // only for the app when it starts, a blank to-do can be one that's being typed
    pub fn tidy(&self) -> Result<()> {
        self.conn
            .execute("DELETE FROM tasks WHERE TRIM(title) = '' AND TRIM(notes) = '' AND uid NOT IN (SELECT task FROM checklist)", [])?;
        let month_ago = now_millis() - 30 * 86_400_000;
        self.conn.execute("DELETE FROM tasks WHERE trashed_at < ?1", [month_ago])?;
        self.conn.execute("DELETE FROM projects WHERE trashed_at < ?1", [month_ago])?;
        Ok(())
    }

    pub fn transaction<T>(&mut self, f: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        // locks right away, or it fails when another program writes between a read and a write
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        match f(self) {
            Ok(v) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }

    pub fn task(&self, uid: &str) -> Result<Option<Task>> {
        self.conn.query_row(&format!("SELECT {TASK_COLS} FROM tasks WHERE uid = ?1"), [uid], task_row).optional()
    }

    fn tasks_where(&self, clause: &str, args: impl rusqlite::Params) -> Result<Vec<Task>> {
        let mut stmt = self.conn.prepare(&format!("SELECT {TASK_COLS} FROM tasks WHERE {clause}"))?;
        stmt.query_map(args, task_row)?.collect()
    }

    pub fn project(&self, uid: &str) -> Result<Option<Project>> {
        self.conn.query_row(&format!("SELECT {PROJECT_COLS} FROM projects WHERE uid = ?1"), [uid], project_row).optional()
    }

    fn projects_where(&self, clause: &str, args: impl rusqlite::Params) -> Result<Vec<Project>> {
        let mut stmt = self.conn.prepare(&format!("SELECT {PROJECT_COLS} FROM projects WHERE {clause}"))?;
        stmt.query_map(args, project_row)?.collect()
    }

    pub fn areas(&self) -> Result<Vec<Area>> {
        let mut stmt = self.conn.prepare("SELECT uid, title, sort_order, collapsed, local FROM areas ORDER BY sort_order")?;
        stmt.query_map([], |r| {
            Ok(Area { uid: r.get(0)?, title: r.get(1)?, sort_order: r.get(2)?, collapsed: r.get(3)?, local: r.get(4)? })
        })?
        .collect()
    }

    pub fn headings(&self) -> Result<Vec<Heading>> {
        let mut stmt = self.conn.prepare("SELECT uid, project, title, sort_order FROM headings ORDER BY sort_order")?;
        stmt.query_map([], |r| Ok(Heading { uid: r.get(0)?, project: r.get(1)?, title: r.get(2)?, sort_order: r.get(3)? }))?.collect()
    }

    pub fn tags(&self) -> Result<Vec<Tag>> {
        let mut stmt = self.conn.prepare("SELECT uid, title, sort_order FROM tags ORDER BY sort_order, title")?;
        stmt.query_map([], |r| Ok(Tag { uid: r.get(0)?, title: r.get(1)?, sort_order: r.get(2)? }))?.collect()
    }

    pub fn checklist(&self, task: &str) -> Result<Vec<ChecklistItem>> {
        let mut stmt = self.conn.prepare("SELECT uid, task, title, done, sort_order FROM checklist WHERE task = ?1 ORDER BY sort_order")?;
        stmt.query_map([task], |r| {
            Ok(ChecklistItem { uid: r.get(0)?, task: r.get(1)?, title: r.get(2)?, done: r.get(3)?, sort_order: r.get(4)? })
        })?
        .collect()
    }

    pub fn task_tags(&self, task: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT tags.title FROM task_tags JOIN tags ON tags.uid = task_tags.tag WHERE task_tags.task = ?1 ORDER BY tags.sort_order, tags.title",
        )?;
        stmt.query_map([task], |r| r.get(0))?.collect()
    }

    pub fn detail(&self, uid: &str) -> Result<Option<TaskDetail>> {
        let Some(task) = self.task(uid)? else { return Ok(None) };
        Ok(Some(TaskDetail { checklist: self.checklist(uid)?, tags: self.task_tags(uid)?, task }))
    }

    pub fn snapshot(&self, keep: &[String]) -> Result<Snapshot> {
        let mut tasks = self.tasks_where("status = 'OPEN' AND trashed_at IS NULL ORDER BY sort_order", [])?;
        for uid in keep {
            if let Some(t) = self.task(uid)? {
                if !t.is_open() && t.trashed_at.is_none() {
                    tasks.push(t);
                }
            }
        }
        let projects = self.projects_where("trashed_at IS NULL AND status = 'OPEN' ORDER BY sort_order", [])?;
        let mut task_tags: HashMap<String, Vec<String>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT task_tags.task, tags.title FROM task_tags JOIN tags ON tags.uid = task_tags.tag ORDER BY tags.sort_order, tags.title",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for row in rows {
                let (task, tag) = row?;
                task_tags.entry(task).or_default().push(tag);
            }
        }
        let mut checklist = HashMap::new();
        {
            let mut stmt = self.conn.prepare("SELECT task, SUM(done), COUNT(*) FROM checklist GROUP BY task")?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, u32>(2)?)))?;
            for row in rows {
                let (task, done, total) = row?;
                checklist.insert(task, (done, total));
            }
        }
        let mut progress = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT project, SUM(status != 'OPEN'), COUNT(*) FROM tasks WHERE project IS NOT NULL AND trashed_at IS NULL GROUP BY project",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?, r.get::<_, u32>(2)?)))?;
            for row in rows {
                let (project, done, total) = row?;
                progress.insert(project, (done, total));
            }
        }
        Ok(Snapshot {
            tasks,
            projects,
            areas: self.areas()?,
            headings: self.headings()?,
            tags: self.tags()?,
            task_tags,
            checklist,
            progress,
            issues: self.issue_states()?,
        })
    }

    // in Rust, since SQLite only lowercases ASCII and people type æøå
    pub fn search(&self, query: &str) -> Result<Vec<Task>> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Ok(vec![]);
        }
        let mut found: Vec<Task> = self
            .tasks_where("trashed_at IS NULL ORDER BY status != 'OPEN', sort_order", [])?
            .into_iter()
            .filter(|t| t.title.to_lowercase().contains(&q) || t.notes.to_lowercase().contains(&q))
            .collect();
        found.truncate(30);
        Ok(found)
    }

    pub fn reminders_on(&self, day: NaiveDate) -> Result<Vec<Task>> {
        self.tasks_where(
            "status = 'OPEN' AND trashed_at IS NULL AND start != 'SOMEDAY' AND start_date = ?1 AND reminder IS NOT NULL",
            [day.to_string()],
        )
    }

    pub fn any_reminders_from(&self, day: NaiveDate) -> Result<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM tasks WHERE status = 'OPEN' AND trashed_at IS NULL AND start != 'SOMEDAY'
             AND start_date >= ?1 AND reminder IS NOT NULL)",
            [day.to_string()],
            |r| r.get(0),
        )
    }

    pub fn uids(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT uid FROM tasks WHERE trashed_at IS NULL")?;
        stmt.query_map([], |r| r.get(0))?.collect()
    }

    pub fn logged(&self, project: Option<&str>, limit: u32) -> Result<Vec<Task>> {
        match project {
            Some(p) => self.tasks_where(
                "status != 'OPEN' AND trashed_at IS NULL AND project = ?1 ORDER BY completed_at DESC LIMIT ?2",
                params![p, limit],
            ),
            None => self.tasks_where("status != 'OPEN' AND trashed_at IS NULL ORDER BY completed_at DESC LIMIT ?1", [limit]),
        }
    }

    pub fn logged_projects(&self) -> Result<Vec<Project>> {
        self.projects_where("status != 'OPEN' AND trashed_at IS NULL ORDER BY completed_at DESC", [])
    }

    pub fn trashed(&self) -> Result<(Vec<Task>, Vec<Project>)> {
        Ok((
            self.tasks_where(
                "trashed_at IS NOT NULL AND (project IS NULL OR project NOT IN (SELECT uid FROM projects WHERE trashed_at IS NOT NULL)) ORDER BY trashed_at DESC",
                [],
            )?,
            self.projects_where("trashed_at IS NOT NULL ORDER BY trashed_at DESC", [])?,
        ))
    }

    fn min_order(&self, column: &str) -> Result<f64> {
        let v: Option<f64> = self.conn.query_row(&format!("SELECT MIN({column}) FROM tasks"), [], |r| r.get(0))?;
        Ok(v.unwrap_or(0.0))
    }

    fn save(&self, t: &Task) -> Result<()> {
        self.conn.execute(
            &format!("INSERT OR REPLACE INTO tasks ({TASK_COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)"),
            params![
                t.uid,
                t.title,
                t.notes,
                t.start.as_str(),
                t.start_date,
                t.evening,
                t.deadline,
                t.project,
                t.heading,
                t.area,
                t.status.as_str(),
                t.completed_at,
                t.trashed_at,
                t.sort_order,
                t.today_order,
                t.created_at,
                t.reminder,
                t.repeat,
                t.repeated_from
            ],
        )?;
        Ok(())
    }

    // REPLACE would delete the row first and take its checklist and tags with it
    fn update(&self, t: &Task) -> Result<()> {
        self.conn.execute(
            "UPDATE tasks SET title = ?2, notes = ?3, start = ?4, start_date = ?5, evening = ?6, deadline = ?7, project = ?8,
             heading = ?9, area = ?10, status = ?11, completed_at = ?12, trashed_at = ?13, sort_order = ?14, today_order = ?15,
             reminder = ?16, repeat = ?17
             WHERE uid = ?1",
            params![
                t.uid,
                t.title,
                t.notes,
                t.start.as_str(),
                t.start_date,
                t.evening,
                t.deadline,
                t.project,
                t.heading,
                t.area,
                t.status.as_str(),
                t.completed_at,
                t.trashed_at,
                t.sort_order,
                t.today_order,
                t.reminder,
                t.repeat
            ],
        )?;
        Ok(())
    }

    fn edit(&self, uids: &[String], mut change: impl FnMut(&mut Task)) -> Result<()> {
        for uid in uids {
            if let Some(mut t) = self.task(uid)? {
                change(&mut t);
                self.update(&t)?;
            }
        }
        Ok(())
    }

    pub fn add_task(&mut self, new: NewTask, today: NaiveDate) -> Result<String> {
        self.transaction(|s| {
            let now = now_millis();
            let mut task = Task {
                uid: new_uid(),
                title: new.title.trim().to_string(),
                notes: new.notes.clone(),
                start: Start::Inbox,
                start_date: None,
                evening: false,
                deadline: new.deadline,
                project: None,
                heading: None,
                area: None,
                status: Status::Open,
                completed_at: None,
                trashed_at: None,
                sort_order: s.min_order("sort_order")? - 1.0,
                today_order: s.min_order("today_order")? - 1.0,
                created_at: now,
                reminder: None,
                repeat: None,
                repeated_from: None,
            };
            if let Some(order) = new.order {
                if new.in_today { task.today_order = order } else { task.sort_order = order }
            }
            if let Some(d) = &new.destination {
                s.place(&mut task, d)?;
            }
            if let Some(w) = &new.when {
                task.schedule(Some(w), today);
                if task.start_date.is_some() {
                    task.reminder = new.reminder.clone();
                }
            }
            s.save(&task)?;
            for (i, title) in new.checklist.iter().enumerate() {
                s.conn.execute(
                    "INSERT INTO checklist (uid, task, title, done, sort_order) VALUES (?1, ?2, ?3, 0, ?4)",
                    params![new_uid(), task.uid, title, i as f64 + 1.0],
                )?;
            }
            s.set_tags_inner(&task.uid, &new.tags)?;
            Ok(task.uid)
        })
    }

    fn place(&self, t: &mut Task, d: &Destination) -> Result<()> {
        let leave_inbox = |t: &mut Task| {
            if t.start == Start::Inbox {
                t.start = Start::Anytime
            }
        };
        match d {
            Destination::Inbox => {
                t.project = None;
                t.heading = None;
                t.area = None;
                t.start = Start::Inbox;
                t.start_date = None;
                t.evening = false;
            }
            Destination::Nowhere => {
                t.project = None;
                t.heading = None;
                t.area = None;
                leave_inbox(t);
            }
            Destination::Area(a) => {
                t.project = None;
                t.heading = None;
                t.area = Some(a.clone());
                leave_inbox(t);
            }
            Destination::Project(p) => {
                t.project = Some(p.clone());
                t.heading = None;
                t.area = None;
                leave_inbox(t);
            }
            Destination::Heading(h) => {
                let project: Option<String> =
                    self.conn.query_row("SELECT project FROM headings WHERE uid = ?1", [h], |r| r.get(0)).optional()?;
                if let Some(p) = project {
                    t.project = Some(p);
                    t.heading = Some(h.clone());
                    t.area = None;
                    leave_inbox(t);
                }
            }
        }
        Ok(())
    }

    pub fn set_title(&self, uid: &str, title: &str) -> Result<()> {
        self.edit(&[uid.to_string()], |t| t.title = title.to_string())
    }

    pub fn set_notes(&self, uid: &str, notes: &str) -> Result<()> {
        self.edit(&[uid.to_string()], |t| t.notes = notes.to_string())
    }

    pub fn schedule(&mut self, uids: &[String], choice: Option<When>, today: NaiveDate) -> Result<()> {
        self.transaction(|s| {
            let top = s.min_order("today_order")? - 1.0;
            let n = uids.len() as f64;
            let mut i = 0.0;
            s.edit(uids, |t| {
                let before = t.when(today);
                t.schedule(choice.as_ref(), today);
                let into_today =
                    matches!(choice, Some(When::Today) | Some(When::Evening)) && !matches!(before, Some(When::Today) | Some(When::Evening));
                if into_today {
                    t.today_order = top - n + i;
                }
                i += 1.0;
            })
        })
    }

    pub fn set_reminder(&self, uids: &[String], reminder: Option<&str>) -> Result<()> {
        self.edit(uids, |t| {
            if t.start_date.is_some() && t.start != Start::Someday {
                t.reminder = reminder.map(str::to_string);
            }
        })
    }

    pub fn set_deadline(&self, uids: &[String], deadline: Option<NaiveDate>) -> Result<()> {
        self.edit(uids, |t| t.deadline = deadline)
    }

    // the next round counts from the start date, so it needs one
    pub fn set_repeat(&self, uids: &[String], rule: Option<&RepeatRule>, today: NaiveDate) -> Result<()> {
        self.edit(uids, |t| {
            t.repeat = rule.map(RepeatRule::encode);
            if rule.is_some() && (t.start_date.is_none() || t.start != Start::Anytime) {
                t.start = Start::Anytime;
                t.start_date = Some(today);
            }
        })
    }

    pub fn set_status(&mut self, uids: &[String], status: Status, today: NaiveDate) -> Result<()> {
        let now = now_millis();
        self.transaction(|s| {
            for uid in uids {
                let Some(mut t) = s.task(uid)? else { continue };
                let was_open = t.is_open();
                t.status = status;
                t.completed_at = if status == Status::Open { None } else { Some(now) };
                s.update(&t)?;
                if was_open && status != Status::Open {
                    if let Some(rule) = t.repeat.as_deref().and_then(RepeatRule::decode) {
                        s.repeat_next(&t, &rule, today, now)?;
                    }
                }
                if !was_open && status == Status::Open {
                    s.conn.execute("DELETE FROM tasks WHERE repeated_from = ?1 AND status = 'OPEN'", [uid])?;
                }
            }
            Ok(())
        })
    }

    fn repeat_next(&self, t: &Task, rule: &RepeatRule, today: NaiveDate, now: i64) -> Result<()> {
        let start = t.start_date.unwrap_or(today);
        let next = if rule.after_completion { rule.next_after_completion(today) } else { rule.next_after(start.max(today), start) };
        let mut copy = t.clone();
        // so two devices ticking off the same round offline make the same next one
        copy.uid = derived_uid(&[&t.uid, &next.to_string()]);
        if self.task(&copy.uid)?.is_some() {
            return Ok(());
        }
        copy.status = Status::Open;
        copy.completed_at = None;
        copy.start = Start::Anytime;
        copy.start_date = Some(next);
        copy.deadline = t.deadline.map(|d| next + chrono::Duration::days((d - start).num_days()));
        copy.repeated_from = Some(t.uid.clone());
        copy.created_at = now;
        self.save(&copy)?;
        for item in self.checklist(&t.uid)? {
            self.conn.execute(
                "INSERT OR IGNORE INTO checklist (uid, task, title, done, sort_order) VALUES (?1, ?2, ?3, 0, ?4)",
                params![derived_uid(&[&copy.uid, &item.uid]), copy.uid, item.title, item.sort_order],
            )?;
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO task_tags (task, tag) SELECT ?1, tag FROM task_tags WHERE task = ?2",
            params![copy.uid, t.uid],
        )?;
        Ok(())
    }

    pub fn move_to(&mut self, uids: &[String], destination: &Destination) -> Result<()> {
        self.transaction(|s| {
            for uid in uids {
                if let Some(mut t) = s.task(uid)? {
                    s.place(&mut t, destination)?;
                    s.update(&t)?;
                    s.conn.execute("UPDATE tasks SET local = 0 WHERE uid = ?1 AND local = 1", [uid])?;
                }
            }
            s.settle_local()?;
            Ok(())
        })
    }

    pub fn reorder(&self, orders: &[(String, f64)], in_today: bool, evening: Option<bool>, heading: Option<Option<String>>) -> Result<()> {
        for (uid, order) in orders {
            self.edit(&[uid.clone()], |t| {
                if in_today {
                    t.today_order = *order
                } else {
                    t.sort_order = *order
                }
                if let Some(e) = evening {
                    t.evening = e;
                }
                if let Some(h) = &heading {
                    t.heading = h.clone();
                }
            })?;
        }
        Ok(())
    }

    pub fn trash(&self, uids: &[String]) -> Result<()> {
        let now = now_millis();
        self.edit(uids, |t| t.trashed_at = Some(now))
    }

    pub fn restore(&self, uids: &[String]) -> Result<()> {
        self.edit(uids, |t| t.trashed_at = None)
    }

    pub fn empty_trash(&self) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE trashed_at IS NOT NULL", [])?;
        self.conn.execute("DELETE FROM projects WHERE trashed_at IS NOT NULL", [])?;
        Ok(())
    }

    pub fn duplicate(&mut self, uids: &[String]) -> Result<Vec<String>> {
        self.transaction(|s| {
            let mut copies = vec![];
            for uid in uids {
                let Some(mut t) = s.task(uid)? else { continue };
                t.uid = new_uid();
                t.sort_order += 0.001;
                t.today_order += 0.001;
                t.created_at = now_millis();
                s.save(&t)?;
                for item in s.checklist(uid)? {
                    s.conn.execute(
                        "INSERT INTO checklist (uid, task, title, done, sort_order) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![new_uid(), t.uid, item.title, item.done, item.sort_order],
                    )?;
                }
                s.conn.execute("INSERT INTO task_tags (task, tag) SELECT ?1, tag FROM task_tags WHERE task = ?2", params![t.uid, uid])?;
                copies.push(t.uid);
            }
            Ok(copies)
        })
    }

    pub fn delete_if_blank(&self, uid: &str) -> Result<bool> {
        let n = self.conn.execute(
            "DELETE FROM tasks WHERE uid = ?1 AND TRIM(title) = '' AND TRIM(notes) = '' AND uid NOT IN (SELECT task FROM checklist)",
            [uid],
        )?;
        Ok(n > 0)
    }

    pub fn add_checklist_item(&self, task: &str, after: Option<&str>, title: &str) -> Result<String> {
        let items = self.checklist(task)?;
        let index = after.and_then(|a| items.iter().position(|i| i.uid == a));
        let order = match index {
            None => items.last().map_or(1.0, |i| i.sort_order + 1.0),
            Some(i) if i == items.len() - 1 => items[i].sort_order + 1.0,
            Some(i) => (items[i].sort_order + items[i + 1].sort_order) / 2.0,
        };
        let uid = new_uid();
        self.conn.execute(
            "INSERT INTO checklist (uid, task, title, done, sort_order) VALUES (?1, ?2, ?3, 0, ?4)",
            params![uid, task, title, order],
        )?;
        Ok(uid)
    }

    pub fn set_checklist_title(&self, uid: &str, title: &str) -> Result<()> {
        self.conn.execute("UPDATE checklist SET title = ?2 WHERE uid = ?1", params![uid, title])?;
        Ok(())
    }

    pub fn set_checklist_done(&self, uid: &str, done: bool) -> Result<()> {
        self.conn.execute("UPDATE checklist SET done = ?2 WHERE uid = ?1", params![uid, done])?;
        Ok(())
    }

    pub fn move_checklist_item(&self, uid: &str, order: f64) -> Result<()> {
        self.conn.execute("UPDATE checklist SET sort_order = ?2 WHERE uid = ?1", params![uid, order])?;
        Ok(())
    }

    pub fn delete_checklist_item(&self, uid: &str) -> Result<()> {
        self.conn.execute("DELETE FROM checklist WHERE uid = ?1", [uid])?;
        Ok(())
    }

    fn tag_uid(&self, title: &str) -> Result<String> {
        let title = title.trim();
        if let Some(uid) = self.conn.query_row("SELECT uid FROM tags WHERE title = ?1", [title], |r| r.get(0)).optional()? {
            return Ok(uid);
        }
        let max: Option<f64> = self.conn.query_row("SELECT MAX(sort_order) FROM tags", [], |r| r.get(0))?;
        let uid = new_uid();
        self.conn
            .execute("INSERT INTO tags (uid, title, sort_order) VALUES (?1, ?2, ?3)", params![uid, title, max.unwrap_or(0.0) + 1.0])?;
        Ok(uid)
    }

    fn set_tags_inner(&self, task: &str, titles: &[String]) -> Result<()> {
        let mut wanted = vec![];
        for title in titles.iter().filter(|t| !t.trim().is_empty()) {
            wanted.push(self.tag_uid(title)?);
        }
        let current: Vec<String> = {
            let mut stmt = self.conn.prepare("SELECT tag FROM task_tags WHERE task = ?1")?;
            stmt.query_map([task], |r| r.get(0))?.collect::<Result<_>>()?
        };
        for tag in current.iter().filter(|t| !wanted.contains(t)) {
            self.conn.execute("DELETE FROM task_tags WHERE task = ?1 AND tag = ?2", params![task, tag])?;
        }
        for tag in wanted.iter().filter(|t| !current.contains(t)) {
            self.conn.execute("INSERT OR IGNORE INTO task_tags (task, tag) VALUES (?1, ?2)", params![task, tag])?;
        }
        Ok(())
    }

    pub fn set_tags(&mut self, task: &str, titles: &[String]) -> Result<()> {
        self.transaction(|s| s.set_tags_inner(task, titles))
    }

    fn find_tag(&self, title: &str) -> Result<Option<String>> {
        self.conn.query_row("SELECT uid FROM tags WHERE title = ?1", [title.trim()], |r| r.get(0)).optional()
    }

    // to a name that's taken, the two become one
    pub fn rename_tag(&mut self, from: &str, to: &str) -> Result<()> {
        let to = to.trim();
        let Some(uid) = self.find_tag(from)? else { return Ok(()) };
        if to.is_empty() {
            return Ok(());
        }
        self.transaction(|s| {
            match s.find_tag(to)? {
                Some(other) if other != uid => {
                    s.conn.execute(
                        "INSERT OR IGNORE INTO task_tags (task, tag) SELECT task, ?2 FROM task_tags WHERE tag = ?1",
                        params![uid, other],
                    )?;
                    s.conn.execute("DELETE FROM tags WHERE uid = ?1", [&uid])?;
                }
                _ => {
                    s.conn.execute("UPDATE tags SET title = ?2 WHERE uid = ?1", params![uid, to])?;
                }
            }
            Ok(())
        })
    }

    pub fn delete_tag(&self, title: &str) -> Result<()> {
        self.conn.execute("DELETE FROM tags WHERE title = ?1", [title.trim()])?;
        Ok(())
    }

    pub fn add_heading(&mut self, project: &str, title: &str, after: Option<&str>) -> Result<String> {
        let existing: Vec<Heading> = self.headings()?.into_iter().filter(|h| h.project == project).collect();
        let index = after.and_then(|a| existing.iter().position(|h| h.uid == a));
        let order = match index {
            _ if existing.is_empty() => 1.0,
            None => existing.last().map_or(1.0, |h| h.sort_order + 1.0),
            Some(i) if i == existing.len() - 1 => existing[i].sort_order + 1.0,
            Some(i) => (existing[i].sort_order + existing[i + 1].sort_order) / 2.0,
        };
        let uid = new_uid();
        self.conn.execute(
            "INSERT INTO headings (uid, project, title, sort_order) VALUES (?1, ?2, ?3, ?4)",
            params![uid, project, title, order],
        )?;
        Ok(uid)
    }

    pub fn rename_heading(&self, uid: &str, title: &str) -> Result<()> {
        self.conn.execute("UPDATE headings SET title = ?2 WHERE uid = ?1", params![uid, title])?;
        Ok(())
    }

    pub fn move_heading(&self, uid: &str, order: f64) -> Result<()> {
        self.conn.execute("UPDATE headings SET sort_order = ?2 WHERE uid = ?1", params![uid, order])?;
        Ok(())
    }

    pub fn delete_heading(&self, uid: &str) -> Result<()> {
        self.conn.execute("DELETE FROM headings WHERE uid = ?1", [uid])?;
        Ok(())
    }

    fn save_project(&self, p: &Project) -> Result<()> {
        self.conn.execute(
            "INSERT INTO projects (uid, title, notes, area, start, start_date, deadline, status, sort_order, created_at, local)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                p.uid,
                p.title,
                p.notes,
                p.area,
                p.start.as_str(),
                p.start_date,
                p.deadline,
                p.status.as_str(),
                p.sort_order,
                p.created_at,
                p.local
            ],
        )?;
        Ok(())
    }

    fn new_project(&self, title: &str, area: Option<String>, local: bool) -> Result<Project> {
        let max: Option<f64> = self.conn.query_row("SELECT MAX(sort_order) FROM projects", [], |r| r.get(0))?;
        Ok(Project {
            uid: new_uid(),
            title: title.to_string(),
            notes: String::new(),
            area,
            start: Start::Anytime,
            start_date: None,
            deadline: None,
            status: Status::Open,
            completed_at: None,
            trashed_at: None,
            sort_order: max.unwrap_or(0.0) + 1.0,
            created_at: now_millis(),
            local,
        })
    }

    // the checklist becomes its to-dos, and they get its tags
    pub fn task_to_project(&mut self, uid: &str) -> Result<Option<String>> {
        let Some(t) = self.task(uid)?.filter(|t| t.is_open() && t.trashed_at.is_none()) else { return Ok(None) };
        let parent = match &t.project {
            Some(p) => self.project(p)?,
            None => None,
        };
        let area = parent.as_ref().map_or(t.area.clone(), |p| p.area.clone());
        let items = self.checklist(uid)?;
        let tags = self.task_tags(uid)?;
        self.transaction(|s| {
            let mut project = s.new_project(&t.title, area, parent.is_some_and(|p| p.local))?;
            project.notes = t.notes.clone();
            project.start = if t.start == Start::Someday { Start::Someday } else { Start::Anytime };
            project.start_date = t.start_date;
            project.deadline = t.deadline;
            s.save_project(&project)?;
            for (i, item) in items.iter().enumerate() {
                let task = Task {
                    uid: new_uid(),
                    title: item.title.clone(),
                    notes: String::new(),
                    start: Start::Anytime,
                    start_date: None,
                    evening: false,
                    deadline: None,
                    project: Some(project.uid.clone()),
                    heading: None,
                    area: None,
                    status: if item.done { Status::Completed } else { Status::Open },
                    completed_at: item.done.then_some(project.created_at),
                    trashed_at: None,
                    sort_order: i as f64 + 1.0,
                    today_order: 0.0,
                    created_at: project.created_at,
                    reminder: None,
                    repeat: None,
                    repeated_from: None,
                };
                s.save(&task)?;
                s.set_tags_inner(&task.uid, &tags)?;
            }
            s.conn.execute("DELETE FROM tasks WHERE uid = ?1", [uid])?;
            Ok(Some(project.uid))
        })
    }

    pub fn heading_to_project(&mut self, uid: &str) -> Result<Option<String>> {
        let Some(h) = self.headings()?.into_iter().find(|h| h.uid == uid) else { return Ok(None) };
        let Some(parent) = self.project(&h.project)? else { return Ok(None) };
        self.transaction(|s| {
            let mut project = s.new_project(&h.title, parent.area.clone(), parent.local)?;
            project.start = parent.start;
            project.start_date = parent.start_date;
            s.save_project(&project)?;
            s.conn.execute("UPDATE tasks SET project = ?2, heading = NULL WHERE heading = ?1", params![uid, project.uid])?;
            s.conn.execute("DELETE FROM headings WHERE uid = ?1", [uid])?;
            Ok(Some(project.uid))
        })
    }

    pub fn add_project(&self, area: Option<&str>, title: &str) -> Result<String> {
        let max: Option<f64> = self.conn.query_row("SELECT MAX(sort_order) FROM projects", [], |r| r.get(0))?;
        let uid = new_uid();
        self.conn.execute(
            "INSERT INTO projects (uid, title, area, sort_order, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![uid, title, area, max.unwrap_or(0.0) + 1.0, now_millis()],
        )?;
        Ok(uid)
    }

    pub fn set_project_title(&self, uid: &str, title: &str) -> Result<()> {
        self.conn.execute("UPDATE projects SET title = ?2 WHERE uid = ?1", params![uid, title])?;
        Ok(())
    }

    pub fn set_project_notes(&self, uid: &str, notes: &str) -> Result<()> {
        self.conn.execute("UPDATE projects SET notes = ?2 WHERE uid = ?1", params![uid, notes])?;
        Ok(())
    }

    pub fn move_project(&self, uid: &str, area: Option<&str>, order: Option<f64>) -> Result<()> {
        self.conn.execute("UPDATE projects SET area = ?2 WHERE uid = ?1", params![uid, area])?;
        if let Some(o) = order {
            self.conn.execute("UPDATE projects SET sort_order = ?2 WHERE uid = ?1", params![uid, o])?;
        }
        self.settle_local()
    }

    pub fn schedule_project(&self, uid: &str, choice: Option<When>, today: NaiveDate) -> Result<()> {
        let (start, date) = match choice {
            Some(When::Someday) => (Start::Someday, None),
            Some(When::On { date }) if date > today => (Start::Anytime, Some(date)),
            Some(_) => (Start::Anytime, Some(today)),
            None => (Start::Anytime, None),
        };
        self.conn.execute("UPDATE projects SET start = ?2, start_date = ?3 WHERE uid = ?1", params![uid, start.as_str(), date])?;
        Ok(())
    }

    pub fn set_project_deadline(&self, uid: &str, deadline: Option<NaiveDate>) -> Result<()> {
        self.conn.execute("UPDATE projects SET deadline = ?2 WHERE uid = ?1", params![uid, deadline])?;
        Ok(())
    }

    pub fn complete_project(&mut self, uid: &str, status: Status) -> Result<()> {
        let now = now_millis();
        self.transaction(|s| {
            if status == Status::Open {
                s.conn.execute("UPDATE projects SET status = 'OPEN', completed_at = NULL WHERE uid = ?1", [uid])?;
                return Ok(());
            }
            let open = s.tasks_where("project = ?1 AND status = 'OPEN'", [uid])?;
            s.edit(&open.into_iter().map(|t| t.uid).collect::<Vec<_>>(), |t| {
                t.status = status;
                t.completed_at = Some(now);
            })?;
            s.conn.execute("UPDATE projects SET status = ?2, completed_at = ?3 WHERE uid = ?1", params![uid, status.as_str(), now])?;
            Ok(())
        })
    }

    pub fn trash_project(&mut self, uid: &str) -> Result<()> {
        let now = now_millis();
        self.transaction(|s| {
            s.conn.execute("UPDATE tasks SET trashed_at = ?2 WHERE project = ?1 AND trashed_at IS NULL", params![uid, now])?;
            s.conn.execute("UPDATE projects SET trashed_at = ?2 WHERE uid = ?1", params![uid, now])?;
            Ok(())
        })
    }

    pub fn restore_project(&mut self, uid: &str) -> Result<()> {
        self.transaction(|s| {
            if let Some(p) = s.project(uid)? {
                if let Some(at) = p.trashed_at {
                    s.conn.execute("UPDATE tasks SET trashed_at = NULL WHERE project = ?1 AND trashed_at = ?2", params![uid, at])?;
                }
                s.conn.execute("UPDATE projects SET trashed_at = NULL WHERE uid = ?1", [uid])?;
            }
            Ok(())
        })
    }

    pub fn add_area(&self, title: &str) -> Result<String> {
        let max: Option<f64> = self.conn.query_row("SELECT MAX(sort_order) FROM areas", [], |r| r.get(0))?;
        let uid = new_uid();
        self.conn
            .execute("INSERT INTO areas (uid, title, sort_order) VALUES (?1, ?2, ?3)", params![uid, title, max.unwrap_or(0.0) + 1.0])?;
        Ok(uid)
    }

    pub fn rename_area(&self, uid: &str, title: &str) -> Result<()> {
        self.conn.execute("UPDATE areas SET title = ?2 WHERE uid = ?1", params![uid, title])?;
        Ok(())
    }

    pub fn move_area(&self, uid: &str, order: f64) -> Result<()> {
        self.conn.execute("UPDATE areas SET sort_order = ?2 WHERE uid = ?1", params![uid, order])?;
        Ok(())
    }

    pub fn set_area_collapsed(&self, uid: &str, collapsed: bool) -> Result<()> {
        self.conn.execute("UPDATE areas SET collapsed = ?2 WHERE uid = ?1", params![uid, collapsed])?;
        Ok(())
    }

    pub fn delete_area(&mut self, uid: &str) -> Result<()> {
        let now = now_millis();
        self.transaction(|s| {
            // what was in a local area stays local without it
            s.conn.execute("UPDATE projects SET local = 1 WHERE area IN (SELECT uid FROM areas WHERE uid = ?1 AND local = 1)", [uid])?;
            s.conn.execute("UPDATE tasks SET local = 1 WHERE area IN (SELECT uid FROM areas WHERE uid = ?1 AND local = 1)", [uid])?;
            s.conn.execute("UPDATE tasks SET trashed_at = ?2 WHERE area = ?1 AND trashed_at IS NULL", params![uid, now])?;
            s.conn.execute(
                "UPDATE tasks SET trashed_at = ?2 WHERE project IN (SELECT uid FROM projects WHERE area = ?1) AND trashed_at IS NULL",
                params![uid, now],
            )?;
            s.conn.execute("UPDATE projects SET trashed_at = ?2, area = NULL WHERE area = ?1", params![uid, now])?;
            s.conn.execute("DELETE FROM areas WHERE uid = ?1", [uid])?;
            Ok(())
        })
    }

    // no tombstones either, or the deletions would spread to the other devices
    pub fn clear_for_sync(&mut self) -> Result<()> {
        self.forget_history();
        self.transaction(|s| {
            s.conn.execute_batch(
                "DELETE FROM task_tags; DELETE FROM checklist; DELETE FROM tasks; DELETE FROM headings;
                 DELETE FROM projects; DELETE FROM areas; DELETE FROM tags; DELETE FROM tombstones; DELETE FROM synced;",
            )
        })
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        self.conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)", params![key, value])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    #[test]
    fn scheduling_for_today_puts_it_on_top() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let a = s.add_task(NewTask { title: "A".into(), when: Some(When::Today), ..Default::default() }, today).unwrap();
        let b = s.add_task(NewTask { title: "B".into(), ..Default::default() }, today).unwrap();
        s.schedule(&[b.clone()], Some(When::Today), today).unwrap();
        let a = s.task(&a).unwrap().unwrap();
        let b = s.task(&b).unwrap().unwrap();
        assert!(b.today_order < a.today_order);
        assert_eq!(b.start, Start::Anytime);
    }

    #[test]
    fn ticking_off_a_repeating_to_do_makes_the_next_round() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2026-11-13");
        let a = s
            .add_task(
                NewTask { title: "Water plants".into(), when: Some(When::Today), checklist: vec!["Ferns".into()], ..Default::default() },
                today,
            )
            .unwrap();
        s.conn.execute("UPDATE tasks SET repeat = 'S|WEEK|1|' WHERE uid = ?1", [&a]).unwrap();
        s.set_status(&[a.clone()], Status::Completed, today).unwrap();
        let next = derived_uid(&[&a, "2026-11-20"]);
        let copy = s.task(&next).unwrap().unwrap();
        assert_eq!(copy.start_date, Some(day("2026-11-20")));
        assert_eq!(copy.repeated_from, Some(a.clone()));
        assert_eq!(s.checklist(&next).unwrap().len(), 1);
        s.set_status(&[a], Status::Open, today).unwrap();
        assert!(s.task(&next).unwrap().is_none());
    }

    #[test]
    fn a_repeat_starts_today_when_the_to_do_has_no_date() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2026-12-18");
        let a = s.add_task(NewTask { title: "Bins".into(), ..Default::default() }, today).unwrap();
        let b = s
            .add_task(NewTask { title: "Haircut".into(), when: Some(When::On { date: day("2026-12-30") }), ..Default::default() }, today)
            .unwrap();
        let rule = RepeatRule::decode("S|WEEK|2|4|").unwrap();
        s.set_repeat(&[a.clone(), b.clone()], Some(&rule), today).unwrap();
        let (a_task, b_task) = (s.task(&a).unwrap().unwrap(), s.task(&b).unwrap().unwrap());
        assert_eq!(a_task.repeat.as_deref(), Some("S|WEEK|2|4|"));
        assert_eq!((a_task.start, a_task.start_date), (Start::Anytime, Some(today)));
        assert_eq!(b_task.start_date, Some(day("2026-12-30")));
        s.set_repeat(&[a.clone()], None, today).unwrap();
        let a_task = s.task(&a).unwrap().unwrap();
        assert_eq!((a_task.repeat, a_task.start_date), (None, Some(today)));
    }

    #[test]
    fn search_ignores_case_for_norwegian_letters_too() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-07-03");
        s.add_task(NewTask { title: "Ring Ærlig Øl".into(), ..Default::default() }, today).unwrap();
        s.add_task(NewTask { title: "Milk".into(), notes: "the ØKOLOGISKE one".into(), ..Default::default() }, today).unwrap();
        assert_eq!(s.search("ærlig").unwrap().len(), 1);
        assert_eq!(s.search("økologiske").unwrap()[0].title, "Milk");
        assert!(s.search(" ").unwrap().is_empty());
    }

    #[test]
    fn a_reminder_needs_a_date() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2026-10-13");
        let a = s.add_task(NewTask { title: "A".into(), ..Default::default() }, today).unwrap();
        s.set_reminder(&[a.clone()], Some("20:00")).unwrap();
        assert_eq!(s.task(&a).unwrap().unwrap().reminder, None);
        s.schedule(&[a.clone()], Some(When::On { date: day("2026-10-16") }), today).unwrap();
        s.set_reminder(&[a.clone()], Some("20:00")).unwrap();
        assert_eq!(s.task(&a).unwrap().unwrap().reminder.as_deref(), Some("20:00"));
        s.schedule(&[a.clone()], Some(When::Someday), today).unwrap();
        assert_eq!(s.task(&a).unwrap().unwrap().reminder, None);
    }

    #[test]
    fn tags_are_shared_by_name() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let a = s.add_task(NewTask { title: "A".into(), tags: vec!["Errand".into()], ..Default::default() }, today).unwrap();
        let b = s.add_task(NewTask { title: "B".into(), tags: vec!["errand ".into()], ..Default::default() }, today).unwrap();
        assert_eq!(s.tags().unwrap().len(), 1);
        assert_eq!(s.task_tags(&b).unwrap(), vec!["Errand".to_string()]);
        s.set_tags(&a, &[]).unwrap();
        assert!(s.task_tags(&a).unwrap().is_empty());
    }

    #[test]
    fn renaming_a_tag_to_one_that_exists_merges_them() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let a = s.add_task(NewTask { title: "A".into(), tags: vec!["Errand".into()], ..Default::default() }, today).unwrap();
        let b = s.add_task(NewTask { title: "B".into(), tags: vec!["Shop".into(), "Errand".into()], ..Default::default() }, today).unwrap();
        s.rename_tag("errand", " Shop ").unwrap();
        assert_eq!(s.tags().unwrap().len(), 1);
        assert_eq!(s.task_tags(&a).unwrap(), vec!["Shop".to_string()]);
        assert_eq!(s.task_tags(&b).unwrap(), vec!["Shop".to_string()]);
        s.rename_tag("shop", "shop").unwrap();
        assert_eq!(s.task_tags(&a).unwrap(), vec!["shop".to_string()]);
        s.rename_tag("shop", "").unwrap();
        assert_eq!(s.task_tags(&a).unwrap(), vec!["shop".to_string()]);
    }

    #[test]
    fn a_deleted_tag_comes_off_its_to_dos() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let a = s.add_task(NewTask { title: "A".into(), tags: vec!["Errand".into(), "Home".into()], ..Default::default() }, today).unwrap();
        s.delete_tag("errand").unwrap();
        assert_eq!(s.task_tags(&a).unwrap(), vec!["Home".to_string()]);
        assert_eq!(s.tags().unwrap().len(), 1);
    }

    #[test]
    fn a_to_do_becomes_a_project_with_its_checklist_as_to_dos() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let home = s.add_area("Home").unwrap();
        let new = NewTask {
            title: "Paint the hall".into(),
            notes: "Light blue".into(),
            deadline: Some(day("2025-02-01")),
            destination: Some(Destination::Area(home.clone())),
            tags: vec!["Errand".into()],
            checklist: vec!["Buy paint".into(), "Tape the edges".into()],
            ..Default::default()
        };
        let a = s.add_task(new, today).unwrap();
        let first = s.checklist(&a).unwrap()[0].uid.clone();
        s.set_checklist_done(&first, true).unwrap();
        let p = s.task_to_project(&a).unwrap().unwrap();
        assert!(s.task(&a).unwrap().is_none());
        let project = s.project(&p).unwrap().unwrap();
        assert_eq!((project.title.as_str(), project.notes.as_str()), ("Paint the hall", "Light blue"));
        assert_eq!(project.area, Some(home));
        assert_eq!(project.deadline, Some(day("2025-02-01")));
        let uids: Vec<String> = {
            let mut stmt = s.conn.prepare("SELECT uid FROM tasks WHERE project = ?1 ORDER BY sort_order").unwrap();
            stmt.query_map([&p], |r| r.get(0)).unwrap().collect::<Result<_>>().unwrap()
        };
        let tasks: Vec<Task> = uids.iter().map(|u| s.task(u).unwrap().unwrap()).collect();
        assert_eq!(tasks.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Buy paint", "Tape the edges"]);
        assert_eq!(tasks[0].status, Status::Completed);
        assert!(tasks[1].is_open());
        assert_eq!(s.task_tags(&tasks[1].uid).unwrap(), vec!["Errand".to_string()]);
    }

    #[test]
    fn a_to_do_in_a_project_becomes_a_project_in_the_same_area() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let work = s.add_area("Work").unwrap();
        let site = s.add_project(Some(&work), "Website").unwrap();
        let a = s
            .add_task(NewTask { title: "Blog".into(), destination: Some(Destination::Project(site)), ..Default::default() }, today)
            .unwrap();
        let p = s.task_to_project(&a).unwrap().unwrap();
        assert_eq!(s.project(&p).unwrap().unwrap().area, Some(work));
        let done = s.add_task(NewTask { title: "Done".into(), ..Default::default() }, today).unwrap();
        s.set_status(&[done.clone()], Status::Completed, today).unwrap();
        assert_eq!(s.task_to_project(&done).unwrap(), None);
        assert!(s.task(&done).unwrap().is_some());
    }

    #[test]
    fn a_heading_becomes_a_project_with_the_to_dos_under_it() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let work = s.add_area("Work").unwrap();
        let site = s.add_project(Some(&work), "Website").unwrap();
        let content = s.add_heading(&site, "Content", None).unwrap();
        let design = s.add_heading(&site, "Design", None).unwrap();
        let mut under = |title: &str, heading: &str| {
            let d = Destination::Heading(heading.to_string());
            s.add_task(NewTask { title: title.into(), destination: Some(d), ..Default::default() }, today).unwrap()
        };
        let a = under("About page", &content);
        let b = under("Blog", &content);
        let c = under("Fonts", &design);
        let p = s.heading_to_project(&content).unwrap().unwrap();
        let project = s.project(&p).unwrap().unwrap();
        assert_eq!((project.title.as_str(), project.area.as_deref()), ("Content", Some(work.as_str())));
        for uid in [&a, &b] {
            let t = s.task(uid).unwrap().unwrap();
            assert_eq!((t.project.as_deref(), t.heading.as_deref()), (Some(p.as_str()), None));
        }
        assert_eq!(s.task(&c).unwrap().unwrap().heading, Some(design.clone()));
        assert_eq!(s.headings().unwrap().iter().map(|h| h.uid.as_str()).collect::<Vec<_>>(), [design.as_str()]);
    }

    #[test]
    fn reminders_are_for_open_to_dos_on_that_day() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let on = |date: &str| Some(When::On { date: day(date) });
        let mut add = |title: &str, when: Option<When>| {
            let new = NewTask { title: title.into(), when, reminder: Some("09:30".into()), ..Default::default() };
            s.add_task(new, today).unwrap()
        };
        let a = add("Today", Some(When::Today));
        add("Tomorrow", on("2025-01-03"));
        let done = add("Done", Some(When::Today));
        add("No date", None);
        s.set_status(&[done], Status::Completed, today).unwrap();
        let due: Vec<String> = s.reminders_on(today).unwrap().into_iter().map(|t| t.uid).collect();
        assert_eq!(due, vec![a]);
        assert!(s.any_reminders_from(day("2025-01-03")).unwrap());
        assert!(!s.any_reminders_from(day("2025-01-04")).unwrap());
    }

    #[test]
    fn a_trashed_project_comes_back_with_its_to_dos() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-02");
        let p = s.add_project(None, "Move").unwrap();
        let earlier = s
            .add_task(NewTask { title: "Old".into(), destination: Some(Destination::Project(p.clone())), ..Default::default() }, today)
            .unwrap();
        s.trash(&[earlier.clone()]).unwrap();
        s.conn.execute("UPDATE tasks SET trashed_at = trashed_at - 1000", []).unwrap();
        let t = s
            .add_task(NewTask { title: "Pack".into(), destination: Some(Destination::Project(p.clone())), ..Default::default() }, today)
            .unwrap();
        s.trash_project(&p).unwrap();
        s.restore_project(&p).unwrap();
        assert!(s.task(&t).unwrap().unwrap().trashed_at.is_none());
        assert!(s.task(&earlier).unwrap().unwrap().trashed_at.is_some());
    }
}
