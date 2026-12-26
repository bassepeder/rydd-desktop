use crate::model::{Destination, new_uid};
use crate::store::{Result, Store, now_millis};
use crate::sync::{SyncContent, link_uid};
use rusqlite::params;
use std::collections::HashSet;

const AREAS: &str = "SELECT uid FROM areas WHERE local = 1";

fn projects() -> String {
    format!("SELECT uid FROM projects WHERE local = 1 OR area IN ({AREAS})")
}

fn tasks() -> String {
    format!("SELECT uid FROM tasks WHERE local = 1 OR area IN ({AREAS}) OR project IN ({})", projects())
}

fn headings() -> String {
    format!("SELECT uid FROM headings WHERE project IN ({})", projects())
}

fn checklist() -> String {
    format!("SELECT uid FROM checklist WHERE task IN ({})", tasks())
}

impl Store {
    pub fn set_area_local(&self, uid: &str, local: bool) -> Result<()> {
        self.conn.execute("UPDATE areas SET local = ?2 WHERE uid = ?1", params![uid, local])?;
        self.settle_local()
    }

    pub fn set_project_local(&self, uid: &str, local: bool) -> Result<()> {
        self.conn.execute("UPDATE projects SET local = ?2 WHERE uid = ?1", params![uid, local])?;
        self.settle_local()
    }

    // anything that went out in a sync file before and is local now gets a new uid here,
    // and the old one goes out as deleted so the other devices let go of it
    pub(crate) fn settle_local(&self) -> Result<()> {
        let now = now_millis();
        let kinds = [
            ("areas", "area", AREAS.to_string()),
            ("projects", "project", projects()),
            ("headings", "heading", headings()),
            ("tasks", "task", tasks()),
            ("checklist", "checklist", checklist()),
        ];
        for (table, kind, local) in kinds {
            let sql = format!("SELECT uid FROM {table} WHERE uid IN ({local}) AND uid IN (SELECT uid FROM synced WHERE kind = ?1)");
            let mut stmt = self.conn.prepare(&sql)?;
            let gone: Vec<String> = stmt.query_map([kind], |r| r.get(0))?.collect::<Result<_>>()?;
            for old in gone {
                self.conn.execute(&format!("UPDATE {table} SET uid = ?2 WHERE uid = ?1"), params![old, new_uid()])?;
                self.conn
                    .execute("INSERT OR REPLACE INTO tombstones (kind, uid, deleted_at) VALUES (?1, ?2, ?3)", params![kind, old, now])?;
            }
        }
        Ok(())
    }

    pub fn is_local(&self, d: &Destination) -> Result<bool> {
        let (sql, uid) = match d {
            Destination::Area(uid) => (AREAS.to_string(), uid),
            Destination::Project(uid) => (projects(), uid),
            _ => return Ok(false),
        };
        self.conn.query_row(&format!("SELECT ?1 IN ({sql})"), [uid], |r| r.get(0))
    }

    pub fn local_lists(&self) -> Result<Vec<(String, String)>> {
        let sql = format!(
            "SELECT 'area:' || uid, title, sort_order, 0 FROM areas WHERE local = 1
             UNION ALL SELECT 'project:' || uid, title, sort_order, 1 FROM projects
             WHERE uid IN ({}) AND trashed_at IS NULL AND status = 'OPEN' ORDER BY 4, 3",
            projects()
        );
        let mut stmt = self.conn.prepare(&sql)?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }

    // no deletions of things that never left
    pub fn export_content(&self) -> Result<SyncContent> {
        let mut c = self.sync_content()?;
        let set = |sql: String| -> Result<HashSet<String>> {
            let mut stmt = self.conn.prepare(&sql)?;
            stmt.query_map([], |r| r.get(0))?.collect()
        };
        let (areas, projects, headings, tasks) = (set(AREAS.into())?, set(projects())?, set(headings())?, set(tasks())?);
        c.areas.retain(|a| !areas.contains(&a.uid));
        c.projects.retain(|p| !projects.contains(&p.uid));
        c.headings.retain(|h| !headings.contains(&h.uid));
        c.tasks.retain(|t| !tasks.contains(&t.uid));
        c.checklist.retain(|i| !tasks.contains(&i.task));
        let used: HashSet<String> = c.links.iter().map(|l| l.tag.clone()).collect();
        c.links.retain(|l| !tasks.contains(&l.task));
        let shared: HashSet<String> = c.links.iter().map(|l| l.tag.clone()).collect();
        // a tag only on local to-dos would give its name away
        c.tags.retain(|t| shared.contains(&t.uid) || !used.contains(&t.uid));
        let synced = set("SELECT kind || ':' || uid FROM synced".into())?;
        c.deleted.retain(|d| synced.contains(&format!("{}:{}", d.kind, d.uid)));
        Ok(c)
    }

    pub fn mark_synced(&self, c: &SyncContent) -> Result<()> {
        let mut stmt = self.conn.prepare("INSERT OR IGNORE INTO synced (kind, uid) VALUES (?1, ?2)")?;
        let rows = c
            .areas
            .iter()
            .map(|r| ("area", r.uid.clone()))
            .chain(c.projects.iter().map(|r| ("project", r.uid.clone())))
            .chain(c.headings.iter().map(|r| ("heading", r.uid.clone())))
            .chain(c.tasks.iter().map(|r| ("task", r.uid.clone())))
            .chain(c.checklist.iter().map(|r| ("checklist", r.uid.clone())))
            .chain(c.tags.iter().map(|r| ("tag", r.uid.clone())))
            .chain(c.links.iter().map(|r| ("link", link_uid(&r.task, &r.tag))));
        for (kind, uid) in rows {
            stmt.execute(params![kind, uid])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::model::Destination;
    use crate::store::{NewTask, Store};
    use chrono::NaiveDate;

    fn today() -> NaiveDate {
        "2026-12-04".parse().unwrap()
    }

    fn work(s: &mut Store) -> (String, String, String) {
        let area = s.add_area("Work").unwrap();
        let project = s.add_project(Some(&area), "Release").unwrap();
        let task = NewTask {
            title: "Fix the login bug".into(),
            tags: vec!["client".into()],
            checklist: vec!["Write a test".into()],
            destination: Some(Destination::Project(project.clone())),
            ..Default::default()
        };
        let task = s.add_task(task, today()).unwrap();
        (area, project, task)
    }

    #[test]
    fn a_local_area_stays_out_of_the_sync_file() {
        let mut s = Store::in_memory().unwrap();
        let (area, _, _) = work(&mut s);
        s.add_task(NewTask { title: "Buy milk".into(), tags: vec!["errand".into()], ..Default::default() }, today()).unwrap();
        s.set_area_local(&area, true).unwrap();
        let c = s.export_content().unwrap();
        assert!(c.areas.is_empty() && c.projects.is_empty() && c.checklist.is_empty());
        assert_eq!(c.tasks.len(), 1);
        assert_eq!(c.tags.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), vec!["errand"]);
    }

    #[test]
    fn something_synced_that_turns_local_is_deleted_elsewhere_and_kept_here() {
        let mut s = Store::in_memory().unwrap();
        let (area, project, task) = work(&mut s);
        s.mark_synced(&s.export_content().unwrap()).unwrap();
        s.set_area_local(&area, true).unwrap();
        let c = s.export_content().unwrap();
        let gone: Vec<&str> = c.deleted.iter().map(|d| d.uid.as_str()).collect();
        assert!(gone.contains(&area.as_str()) && gone.contains(&project.as_str()) && gone.contains(&task.as_str()));
        assert!(s.task(&task).unwrap().is_none());
        let kept = s.areas().unwrap();
        assert_eq!(kept.len(), 1);
        assert_ne!(kept[0].uid, area);
        let moved = s.search("login").unwrap().remove(0);
        let new_project = moved.project.unwrap();
        assert_ne!(new_project, project);
        assert_eq!(s.project(&new_project).unwrap().unwrap().title, "Release");
    }

    #[test]
    fn a_to_do_moved_into_a_local_area_goes_local() {
        let mut s = Store::in_memory().unwrap();
        let area = s.add_area("Work").unwrap();
        s.set_area_local(&area, true).unwrap();
        let task = s.add_task(NewTask { title: "Review".into(), ..Default::default() }, today()).unwrap();
        s.mark_synced(&s.export_content().unwrap()).unwrap();
        s.move_to(&[task.clone()], &Destination::Area(area.clone())).unwrap();
        let c = s.export_content().unwrap();
        assert!(c.tasks.is_empty());
        assert_eq!(c.deleted.iter().filter(|d| d.uid == task).count(), 1);
        s.move_to(&[s.search("review").unwrap()[0].uid.clone()], &Destination::Inbox).unwrap();
        assert_eq!(s.export_content().unwrap().tasks.len(), 1);
    }

    #[test]
    fn deleting_what_never_left_leaves_no_trace() {
        let mut s = Store::in_memory().unwrap();
        let (area, _, task) = work(&mut s);
        s.set_area_local(&area, true).unwrap();
        s.trash(&[task]).unwrap();
        s.empty_trash().unwrap();
        s.delete_area(&area).unwrap();
        assert!(s.export_content().unwrap().deleted.is_empty());
    }

    #[test]
    fn deleting_a_local_area_keeps_what_was_in_it_local() {
        let mut s = Store::in_memory().unwrap();
        let area = s.add_area("Work").unwrap();
        s.add_task(
            NewTask { title: "Standup notes".into(), destination: Some(Destination::Area(area.clone())), ..Default::default() },
            today(),
        )
        .unwrap();
        s.set_area_local(&area, true).unwrap();
        s.delete_area(&area).unwrap();
        assert!(s.export_content().unwrap().tasks.is_empty());
    }
}
