use crate::store::{Result, Store};
use rusqlite::Connection;

const TABLES: [&str; 7] = ["areas", "projects", "headings", "tasks", "checklist", "tags", "task_tags"];

pub(crate) struct History {
    undo: Vec<Vec<String>>,
    redo: Vec<Vec<String>>,
    version: i64,
}

impl History {
    pub(crate) fn new(version: i64) -> History {
        History { undo: vec![], redo: vec![], version }
    }
}

// only moves when another connection writes
pub(crate) fn data_version(conn: &Connection) -> Result<i64> {
    conn.pragma_query_value(None, "data_version", |r| r.get(0))
}

pub(crate) fn setup(conn: &Connection) -> Result<()> {
    let mut sql = String::from("CREATE TEMP TABLE undo_log (sql TEXT NOT NULL);");
    for table in TABLES {
        let mut stmt = conn.prepare(&format!("PRAGMA main.table_info({table})"))?;
        let cols: Vec<(String, bool)> =
            stmt.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(5)? > 0)))?.collect::<Result<_>>()?;
        let key = cols
            .iter()
            .filter(|(_, pk)| *pk)
            .map(|(c, _)| format!("'{c} = ' || quote(NEW.{c})"))
            .collect::<Vec<_>>()
            .join(" || ' AND ' || ");
        let names = cols.iter().map(|(c, _)| c.as_str()).collect::<Vec<_>>().join(", ");
        // no updated_at, so the sync triggers stamp undone rows as new changes
        let values = cols
            .iter()
            .map(|(c, _)| if c == "updated_at" { "'-1'".to_string() } else { format!("quote(OLD.{c})") })
            .collect::<Vec<_>>()
            .join(" || ', ' || ");
        let edited: Vec<&str> = cols.iter().map(|(c, _)| c.as_str()).filter(|c| *c != "updated_at").collect();
        let changed = edited.iter().map(|c| format!("OLD.{c} IS NOT NEW.{c}")).collect::<Vec<_>>().join(" OR ");
        // only what changed, so a later edit to another column survives the undo
        let set = edited
            .iter()
            .map(|c| format!("CASE WHEN OLD.{c} IS NOT NEW.{c} THEN ', {c} = ' || quote(OLD.{c}) ELSE '' END"))
            .collect::<Vec<_>>()
            .join(" || ");
        sql += &format!(
            "CREATE TEMP TRIGGER undo_{table}_inserted AFTER INSERT ON main.{table} BEGIN
                 INSERT INTO undo_log VALUES ('DELETE FROM {table} WHERE ' || {key});
             END;
             CREATE TEMP TRIGGER undo_{table}_deleted AFTER DELETE ON main.{table} BEGIN
                 INSERT INTO undo_log VALUES ('INSERT INTO {table} ({names}) VALUES (' || {values} || ')');
             END;
             CREATE TEMP TRIGGER undo_{table}_updated AFTER UPDATE ON main.{table} WHEN {changed} BEGIN
                 INSERT INTO undo_log VALUES ('UPDATE {table} SET ' || substr({set}, 3) || ' WHERE ' || {key});
             END;"
        );
    }
    conn.execute_batch(&sql)
}

impl Store {
    pub fn record<T>(&mut self, f: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
        self.forget_if_changed()?;
        self.conn.execute("DELETE FROM temp.undo_log", [])?;
        let out = f(self)?;
        let step = self.take_log()?;
        if !step.is_empty() {
            let mut history = self.history.borrow_mut();
            history.undo.push(step);
            history.redo.clear();
        }
        Ok(out)
    }

    pub fn undo(&mut self) -> Result<bool> {
        self.replay(true)
    }

    pub fn redo(&mut self) -> Result<bool> {
        self.replay(false)
    }

    pub fn forget_history(&self) {
        let mut history = self.history.borrow_mut();
        *history = History::new(history.version);
    }

    // undoing past another program's change could overwrite it
    fn forget_if_changed(&self) -> Result<bool> {
        let version = data_version(&self.conn)?;
        let mut history = self.history.borrow_mut();
        if history.version == version {
            return Ok(false);
        }
        *history = History::new(version);
        Ok(true)
    }

    pub fn changed_elsewhere(&self) -> Result<bool> {
        let version = data_version(&self.conn)?;
        Ok(self.seen.replace(version) != version)
    }

    fn replay(&mut self, undo: bool) -> Result<bool> {
        loop {
            let step = {
                let mut history = self.history.borrow_mut();
                if undo { history.undo.pop() } else { history.redo.pop() }
            };
            let Some(step) = step else { return Ok(false) };
            self.conn.execute("DELETE FROM temp.undo_log", [])?;
            let before = self.conn.total_changes();
            let replayed = self.transaction(|s| {
                // in here nothing else can write between the check and the undo
                if s.forget_if_changed()? {
                    return Ok(false);
                }
                // a step can bring back a to-do before the project it was in
                s.conn.execute_batch("PRAGMA defer_foreign_keys = ON")?;
                step.iter().rev().try_for_each(|sql| s.conn.execute_batch(sql))?;
                Ok(true)
            })?;
            if !replayed {
                return Ok(false);
            }
            let changed = self.conn.total_changes() != before;
            let inverse = self.take_log()?;
            if !inverse.is_empty() {
                let mut history = self.history.borrow_mut();
                if undo { history.redo.push(inverse) } else { history.undo.push(inverse) }
            }
            // skip steps with nothing left to undo, like a blank to-do that got deleted
            if changed {
                return Ok(true);
            }
        }
    }

    fn take_log(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT sql FROM temp.undo_log ORDER BY rowid")?;
        let step = stmt.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>>>()?;
        self.conn.execute("DELETE FROM temp.undo_log", [])?;
        Ok(step)
    }
}

#[cfg(test)]
mod tests {
    use crate::db::tests::TempDb;
    use crate::model::{Destination, Status};
    use crate::store::{NewTask, Store};
    use chrono::NaiveDate;

    fn today() -> NaiveDate {
        "2026-11-26".parse().unwrap()
    }

    fn add(s: &mut Store, title: &str) -> String {
        s.record(|s| s.add_task(NewTask { title: title.into(), ..Default::default() }, today())).unwrap()
    }

    #[test]
    fn undo_and_redo_ticking_off_a_to_do() {
        let mut s = Store::in_memory().unwrap();
        let a = add(&mut s, "Call the landlord");
        s.record(|s| s.set_status(&[a.clone()], Status::Completed, today())).unwrap();
        assert!(s.undo().unwrap());
        assert_eq!(s.task(&a).unwrap().unwrap().status, Status::Open);
        assert!(s.redo().unwrap());
        assert_eq!(s.task(&a).unwrap().unwrap().status, Status::Completed);
    }

    #[test]
    fn undo_brings_back_a_deleted_to_do_with_its_checklist_and_tags() {
        let mut s = Store::in_memory().unwrap();
        let task = NewTask { title: "Pack".into(), tags: vec!["Errand".into()], checklist: vec!["Books".into()], ..Default::default() };
        let a = s.record(|s| s.add_task(task, today())).unwrap();
        s.record(|s| s.trash(&[a.clone()])).unwrap();
        s.record(|s| s.empty_trash()).unwrap();
        assert!(s.task(&a).unwrap().is_none());
        assert!(s.undo().unwrap());
        let detail = s.detail(&a).unwrap().unwrap();
        assert!(detail.task.trashed_at.is_some());
        assert_eq!(detail.checklist.len(), 1);
        assert_eq!(detail.tags, vec!["Errand".to_string()]);
        let tombstones: i64 = s.conn.query_row("SELECT COUNT(*) FROM tombstones", [], |r| r.get(0)).unwrap();
        assert_eq!(tombstones, 0);
    }

    #[test]
    fn undo_brings_back_a_deleted_or_merged_tag() {
        let mut s = Store::in_memory().unwrap();
        let task = NewTask { title: "Pack".into(), tags: vec!["Errand".into(), "Home".into()], ..Default::default() };
        let a = s.record(|s| s.add_task(task, today())).unwrap();
        s.record(|s| s.delete_tag("Errand")).unwrap();
        assert_eq!(s.task_tags(&a).unwrap(), vec!["Home".to_string()]);
        assert!(s.undo().unwrap());
        assert_eq!(s.task_tags(&a).unwrap().len(), 2);
        s.record(|s| s.rename_tag("Errand", "Home")).unwrap();
        assert_eq!(s.task_tags(&a).unwrap(), vec!["Home".to_string()]);
        assert!(s.undo().unwrap());
        assert_eq!(s.task_tags(&a).unwrap().len(), 2);
    }

    #[test]
    fn undo_turns_a_project_back_into_the_to_do() {
        let mut s = Store::in_memory().unwrap();
        let task = NewTask { title: "Paint".into(), tags: vec!["Errand".into()], checklist: vec!["Tape".into()], ..Default::default() };
        let a = s.record(|s| s.add_task(task, today())).unwrap();
        let p = s.record(|s| s.task_to_project(&a)).unwrap().unwrap();
        assert!(s.undo().unwrap());
        assert!(s.project(&p).unwrap().is_none());
        let detail = s.detail(&a).unwrap().unwrap();
        assert_eq!(detail.checklist.len(), 1);
        assert_eq!(detail.tags, vec!["Errand".to_string()]);
        let tasks: i64 = s.conn.query_row("SELECT COUNT(*) FROM tasks", [], |r| r.get(0)).unwrap();
        assert_eq!(tasks, 1);
    }

    #[test]
    fn undo_puts_the_heading_back_over_its_to_dos() {
        let mut s = Store::in_memory().unwrap();
        let site = s.record(|s| s.add_project(None, "Website")).unwrap();
        let content = s.record(|s| s.add_heading(&site, "Content", None)).unwrap();
        let task = NewTask { title: "Blog".into(), destination: Some(Destination::Heading(content.clone())), ..Default::default() };
        let a = s.record(|s| s.add_task(task, today())).unwrap();
        let p = s.record(|s| s.heading_to_project(&content)).unwrap().unwrap();
        assert!(s.undo().unwrap());
        assert!(s.project(&p).unwrap().is_none());
        let t = s.task(&a).unwrap().unwrap();
        assert_eq!((t.project, t.heading), (Some(site), Some(content)));
    }

    #[test]
    fn undo_leaves_a_later_title_change_alone() {
        let mut s = Store::in_memory().unwrap();
        let a = add(&mut s, "Buy milk");
        s.record(|s| s.set_status(&[a.clone()], Status::Completed, today())).unwrap();
        s.set_title(&a, "Buy oat milk").unwrap();
        s.undo().unwrap();
        let task = s.task(&a).unwrap().unwrap();
        assert_eq!(task.status, Status::Open);
        assert_eq!(task.title, "Buy oat milk");
    }

    #[test]
    fn an_undone_change_syncs_as_a_new_one() {
        let mut s = Store::in_memory().unwrap();
        let a = add(&mut s, "Water the plants");
        s.record(|s| s.set_status(&[a.clone()], Status::Completed, today())).unwrap();
        s.conn.execute("UPDATE tasks SET updated_at = 1 WHERE uid = ?1", [&a]).unwrap();
        s.undo().unwrap();
        let updated_at: i64 = s.conn.query_row("SELECT updated_at FROM tasks WHERE uid = ?1", [&a], |r| r.get(0)).unwrap();
        assert!(updated_at > 1);
    }

    #[test]
    fn something_new_clears_redo() {
        let mut s = Store::in_memory().unwrap();
        let a = add(&mut s, "Read");
        s.record(|s| s.set_status(&[a.clone()], Status::Completed, today())).unwrap();
        s.undo().unwrap();
        s.record(|s| s.set_status(&[a.clone()], Status::Canceled, today())).unwrap();
        assert!(!s.redo().unwrap());
        assert_eq!(s.task(&a).unwrap().unwrap().status, Status::Canceled);
    }

    #[test]
    fn undo_brings_back_a_deleted_area_with_what_was_in_it() {
        let mut s = Store::in_memory().unwrap();
        let area = s.record(|s| s.add_area("Home")).unwrap();
        let project = s.record(|s| s.add_project(Some(&area), "Move")).unwrap();
        let task = NewTask { title: "Paint".into(), destination: Some(Destination::Area(area.clone())), ..Default::default() };
        let a = s.record(|s| s.add_task(task, today())).unwrap();
        s.record(|s| s.delete_area(&area)).unwrap();
        assert!(s.undo().unwrap());
        assert_eq!(s.areas().unwrap().len(), 1);
        assert_eq!(s.project(&project).unwrap().unwrap().area, Some(area.clone()));
        let task = s.task(&a).unwrap().unwrap();
        assert_eq!(task.area, Some(area));
        assert!(task.trashed_at.is_none());
    }

    #[test]
    fn dragging_several_to_dos_is_one_step() {
        let mut s = Store::in_memory().unwrap();
        let a = add(&mut s, "A");
        let b = add(&mut s, "B");
        let before = (s.task(&a).unwrap().unwrap().sort_order, s.task(&b).unwrap().unwrap().sort_order);
        s.record(|s| s.reorder(&[(a.clone(), 10.0), (b.clone(), 11.0)], false, None, None)).unwrap();
        assert_eq!(s.task(&b).unwrap().unwrap().sort_order, 11.0);
        s.undo().unwrap();
        assert_eq!((s.task(&a).unwrap().unwrap().sort_order, s.task(&b).unwrap().unwrap().sort_order), before);
    }

    #[test]
    fn a_step_with_nothing_left_to_undo_is_skipped() {
        let mut s = Store::in_memory().unwrap();
        let a = add(&mut s, "Stretch");
        let blank = add(&mut s, "");
        s.delete_if_blank(&blank).unwrap();
        assert!(s.undo().unwrap());
        assert!(s.task(&a).unwrap().is_none());
    }

    #[test]
    fn undo_leaves_another_programs_change_alone() {
        let file = TempDb::new();
        let (mut app, mut other) = (Store::open(&file.0).unwrap(), Store::open(&file.0).unwrap());
        let a = add(&mut app, "Call the landlord");
        app.record(|s| s.set_status(&[a.clone()], Status::Completed, today())).unwrap();
        other.set_status(&[a.clone()], Status::Canceled, today()).unwrap();
        assert!(!app.undo().unwrap());
        assert_eq!(app.task(&a).unwrap().unwrap().status, Status::Canceled);
    }

    #[test]
    fn steps_after_another_programs_change_can_be_undone() {
        let file = TempDb::new();
        let (mut app, other) = (Store::open(&file.0).unwrap(), Store::open(&file.0).unwrap());
        let a = add(&mut app, "Read");
        other.add_area("Home").unwrap();
        app.record(|s| s.set_status(&[a.clone()], Status::Completed, today())).unwrap();
        assert!(app.changed_elsewhere().unwrap());
        assert!(app.undo().unwrap());
        assert_eq!(app.task(&a).unwrap().unwrap().status, Status::Open);
        assert!(!app.undo().unwrap());
        assert!(app.task(&a).unwrap().is_some());
    }

    #[test]
    fn only_another_programs_writes_count_as_changes() {
        let file = TempDb::new();
        let mut app = Store::open(&file.0).unwrap();
        add(&mut app, "Read");
        assert!(!app.changed_elsewhere().unwrap());
        let other = Store::open(&file.0).unwrap();
        other.snapshot(&[]).unwrap();
        assert!(!app.changed_elsewhere().unwrap());
        other.add_area("Home").unwrap();
        assert!(app.changed_elsewhere().unwrap());
        assert!(!app.changed_elsewhere().unwrap());
        drop(other);
        assert!(!app.changed_elsewhere().unwrap());
    }

    #[test]
    fn opening_the_database_leaves_a_blank_to_do_in_another_program() {
        let file = TempDb::new();
        let mut app = Store::open(&file.0).unwrap();
        let blank = add(&mut app, "");
        let other = Store::open(&file.0).unwrap();
        assert!(app.task(&blank).unwrap().is_some());
        other.tidy().unwrap();
        assert!(app.task(&blank).unwrap().is_none());
    }

    #[test]
    fn a_change_can_read_before_it_writes() {
        let file = TempDb::new();
        let (mut app, other) = (Store::open(&file.0).unwrap(), Store::open(&file.0).unwrap());
        std::thread::scope(|s| {
            app.transaction(|app| {
                app.areas()?;
                s.spawn(move || other.add_area("From the terminal").unwrap());
                std::thread::sleep(std::time::Duration::from_millis(100));
                app.add_area("From the app")
            })
            .unwrap();
        });
        assert_eq!(app.areas().unwrap().len(), 2);
    }
}
