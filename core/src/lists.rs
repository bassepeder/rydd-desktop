use crate::model::*;
use crate::store::{Result, Snapshot, Store};
use chrono::{Datelike, Local, Months, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "uid", rename_all = "camelCase")]
pub enum View {
    Inbox,
    Today,
    Upcoming,
    Anytime,
    Someday,
    Logbook,
    Trash,
    Project(String),
    Area(String),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Header {
    Evening,
    Day { date: NaiveDate },
    RestOfMonth { date: NaiveDate },
    Month { date: NaiveDate },
    Year { year: i32 },
    Project { uid: String, title: String, progress: f32 },
    Area { uid: String, title: String },
    Heading { uid: String, title: String },
    Later { count: usize, open: bool },
    Logged { count: usize, open: bool },
    LoggedDay { date: NaiveDate },
    LoggedMonth { date: NaiveDate },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskRow {
    pub uid: String,
    pub title: String,
    pub status: Status,
    pub start: Start,
    pub start_date: Option<NaiveDate>,
    pub evening: bool,
    pub deadline: Option<NaiveDate>,
    pub has_notes: bool,
    pub repeats: bool,
    pub checklist: Option<(u32, u32)>,
    pub tags: Vec<String>,
    pub parent: Option<String>,
    pub project: Option<String>,
    pub heading: Option<String>,
    pub area: Option<String>,
    pub order: f64,
    pub show_date: bool,
    pub issue: Option<String>,
    pub merge: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRow {
    pub uid: String,
    pub title: String,
    pub progress: f32,
    pub deadline: Option<NaiveDate>,
    pub start_date: Option<NaiveDate>,
    pub status: Status,
    pub area: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Item {
    Task(TaskRow),
    Project(ProjectRow),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Section {
    pub key: String,
    pub header: Option<Header>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Default)]
pub struct Extra {
    pub logged: Vec<Task>,
    pub logged_projects: Vec<Project>,
    pub trashed: Vec<Task>,
    pub trashed_projects: Vec<Project>,
    pub show_later: bool,
    pub show_logged: bool,
}

pub fn is_today(t: &Task, today: NaiveDate) -> bool {
    (t.start != Start::Someday && t.start_date.is_some_and(|d| d <= today)) || t.deadline.is_some_and(|d| d <= today)
}

fn is_later(t: &Task, today: NaiveDate) -> bool {
    t.is_open() && (t.start == Start::Someday || t.start_date.is_some_and(|d| d > today))
}

fn upcoming_day(t: &Task, today: NaiveDate) -> Option<NaiveDate> {
    if is_today(t, today) {
        return None;
    }
    let start = t.start_date.filter(|d| t.start != Start::Someday && *d > today);
    start.or_else(|| t.deadline.filter(|d| *d > today && t.start_date.is_none()))
}

fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap()
}

impl Snapshot {
    fn parent_title(&self, t: &Task) -> Option<String> {
        if let Some(p) = &t.project {
            return self.projects.iter().find(|x| &x.uid == p).map(|x| x.title.clone());
        }
        let a = t.area.as_ref()?;
        self.areas.iter().find(|x| &x.uid == a).map(|x| x.title.clone())
    }

    fn progress_of(&self, project: &str) -> f32 {
        match self.progress.get(project) {
            Some((done, total)) if *total > 0 => *done as f32 / *total as f32,
            _ => 0.0,
        }
    }

    pub fn row(&self, t: &Task, with_parent: bool, in_today: bool, show_date: bool) -> Item {
        Item::Task(TaskRow {
            uid: t.uid.clone(),
            title: t.title.clone(),
            status: t.status,
            start: t.start,
            start_date: t.start_date,
            evening: t.evening,
            deadline: t.deadline,
            has_notes: !t.notes.trim().is_empty(),
            repeats: t.repeat.is_some(),
            checklist: self.checklist.get(&t.uid).copied(),
            tags: self.task_tags.get(&t.uid).cloned().unwrap_or_default(),
            parent: if with_parent { self.parent_title(t) } else { None },
            project: t.project.clone(),
            heading: t.heading.clone(),
            area: t.area.clone(),
            order: if in_today { t.today_order } else { t.sort_order },
            show_date,
            issue: crate::issues::find_link(&t.notes).and_then(|l| self.issues.get(&l.url).cloned()),
            merge: crate::issues::find_link(&t.notes).is_some_and(|l| l.merge),
        })
    }

    fn project_item(&self, p: &Project) -> Item {
        Item::Project(ProjectRow {
            uid: p.uid.clone(),
            title: p.title.clone(),
            progress: self.progress_of(&p.uid),
            deadline: p.deadline,
            start_date: p.start_date,
            status: p.status,
            area: p.area.clone(),
        })
    }

    fn project_is_active(&self, t: &Task, today: NaiveDate) -> bool {
        match &t.project {
            None => true,
            Some(p) => self.projects.iter().any(|x| &x.uid == p && x.is_active(today)),
        }
    }
}

fn section(key: impl Into<String>, header: Option<Header>, items: Vec<Item>) -> Section {
    Section { key: key.into(), header, items }
}

impl Store {
    pub fn list(&self, view: &View, keep: &[String], show_later: bool, show_logged: bool, today: NaiveDate) -> Result<Vec<Section>> {
        let mut extra = Extra { show_later, show_logged, ..Default::default() };
        match view {
            View::Logbook => {
                extra.logged = self.logged(None, 500)?;
                extra.logged_projects = self.logged_projects()?;
            }
            View::Trash => (extra.trashed, extra.trashed_projects) = self.trashed()?,
            View::Project(uid) => extra.logged = self.logged(Some(uid), 500)?,
            _ => {}
        }
        Ok(build(view, &self.snapshot(keep)?, &extra, today))
    }
}

pub fn build(view: &View, s: &Snapshot, extra: &Extra, today: NaiveDate) -> Vec<Section> {
    match view {
        View::Inbox => inbox(s),
        View::Today => today_list(s, today),
        View::Upcoming => upcoming(s, today),
        View::Anytime => anytime(s, today),
        View::Someday => someday(s),
        View::Logbook => logbook(s, extra, today),
        View::Trash => trash(s, extra),
        View::Project(uid) => project(s, uid, extra, today),
        View::Area(uid) => area(s, uid, extra, today),
    }
}

fn inbox(s: &Snapshot) -> Vec<Section> {
    let items = s
        .tasks
        .iter()
        .filter(|t| t.start == Start::Inbox && t.project.is_none() && t.area.is_none())
        .map(|t| s.row(t, false, false, true))
        .collect();
    vec![section("all", None, items)]
}

fn today_list(s: &Snapshot, today: NaiveDate) -> Vec<Section> {
    let mut open: Vec<&Task> = s.tasks.iter().filter(|t| is_today(t, today)).collect();
    open.sort_by(|a, b| a.today_order.total_cmp(&b.today_order));
    let day = open.iter().filter(|t| !t.evening).map(|t| s.row(t, true, true, false)).collect();
    let evening: Vec<Item> = open.iter().filter(|t| t.evening).map(|t| s.row(t, true, true, false)).collect();
    let mut sections = vec![section("today", None, day)];
    if !evening.is_empty() {
        sections.push(section("evening", Some(Header::Evening), evening));
    }
    sections
}

fn upcoming(s: &Snapshot, today: NaiveDate) -> Vec<Section> {
    let horizon = first_of_month(today) + Months::new(12);
    let mut by_day: BTreeMap<NaiveDate, Vec<Item>> = BTreeMap::new();
    for t in &s.tasks {
        if let Some(d) = upcoming_day(t, today) {
            by_day.entry(d).or_default().push(s.row(t, true, false, false));
        }
    }
    let mut sections = vec![];
    for offset in 1..=7 {
        let d = today + chrono::Days::new(offset);
        sections.push(section(d.to_string(), Some(Header::Day { date: d }), by_day.remove(&d).unwrap_or_default()));
    }
    let week_end = today + chrono::Days::new(7);
    let mut later: Vec<(Header, Vec<Item>)> = vec![];
    for (d, items) in by_day.into_iter().filter(|(d, _)| *d > week_end) {
        let header = if d >= horizon {
            Header::Year { year: d.year() }
        } else if d.year() == week_end.year() && d.month() == week_end.month() {
            Header::RestOfMonth { date: first_of_month(d) }
        } else {
            Header::Month { date: first_of_month(d) }
        };
        let items = items
            .into_iter()
            .map(|i| match i {
                Item::Task(mut r) => {
                    r.show_date = true;
                    Item::Task(r)
                }
                other => other,
            })
            .collect::<Vec<_>>();
        match later.last_mut() {
            Some((h, list)) if *h == header => list.extend(items),
            _ => later.push((header, items)),
        }
    }
    for (header, items) in later {
        let key = match &header {
            Header::Year { year } => format!("y{year}"),
            Header::RestOfMonth { date } => format!("r{date}"),
            Header::Month { date } => format!("m{date}"),
            _ => unreachable!(),
        };
        sections.push(section(key, Some(header), items));
    }
    sections
}

fn grouped(s: &Snapshot, tasks: &[&Task], projects: &[&Project], with_projects_listed: bool) -> Vec<Section> {
    let loose = tasks.iter().filter(|t| t.project.is_none() && t.area.is_none()).map(|t| s.row(t, false, false, true)).collect();
    let mut sections = vec![section("loose", None, loose)];
    let project_section = |p: &Project| -> Option<Section> {
        let items: Vec<Item> =
            tasks.iter().filter(|t| t.project.as_deref() == Some(&p.uid)).map(|t| s.row(t, false, false, true)).collect();
        if items.is_empty() && !with_projects_listed {
            return None;
        }
        Some(section(
            format!("p{}", p.uid),
            Some(Header::Project { uid: p.uid.clone(), title: p.title.clone(), progress: s.progress_of(&p.uid) }),
            items,
        ))
    };
    sections.extend(projects.iter().filter(|p| p.area.is_none()).filter_map(|p| project_section(p)));
    for a in &s.areas {
        let items: Vec<Item> = tasks
            .iter()
            .filter(|t| t.project.is_none() && t.area.as_deref() == Some(&a.uid))
            .map(|t| s.row(t, false, false, true))
            .collect();
        if !items.is_empty() {
            sections.push(section(format!("a{}", a.uid), Some(Header::Area { uid: a.uid.clone(), title: a.title.clone() }), items));
        }
        sections.extend(projects.iter().filter(|p| p.area.as_deref() == Some(&a.uid)).filter_map(|p| project_section(p)));
    }
    sections
}

fn anytime(s: &Snapshot, today: NaiveDate) -> Vec<Section> {
    let tasks: Vec<&Task> = s
        .tasks
        .iter()
        .filter(|t| t.start == Start::Anytime && t.start_date.is_none_or(|d| d <= today) && s.project_is_active(t, today))
        .collect();
    let projects: Vec<&Project> = s.projects.iter().filter(|p| p.is_active(today)).collect();
    grouped(s, &tasks, &projects, false)
}

fn someday(s: &Snapshot) -> Vec<Section> {
    let tasks: Vec<&Task> = s.tasks.iter().filter(|t| t.start == Start::Someday && t.project.is_none()).collect();
    let mut sections = grouped(s, &tasks, &[], false);
    let projects: Vec<Item> = s.projects.iter().filter(|p| p.start == Start::Someday).map(|p| s.project_item(p)).collect();
    if !projects.is_empty() {
        sections.push(section("someday-projects", None, projects));
    }
    sections
}

fn local_day(millis: i64) -> Option<NaiveDate> {
    Local.timestamp_millis_opt(millis).single().map(|d| d.date_naive())
}

fn logbook(s: &Snapshot, extra: &Extra, today: NaiveDate) -> Vec<Section> {
    let yesterday = today.pred_opt().unwrap();
    let mut entries: Vec<(i64, Item)> = extra.logged.iter().map(|t| (t.completed_at.unwrap_or(0), s.row(t, true, false, false))).collect();
    entries.extend(extra.logged_projects.iter().map(|p| (p.completed_at.unwrap_or(0), s.project_item(p))));
    entries.sort_by(|a, b| b.0.cmp(&a.0));
    let mut sections: Vec<Section> = vec![];
    for (at, item) in entries {
        let day = local_day(at).unwrap_or(today);
        let header = if day >= yesterday { Header::LoggedDay { date: day } } else { Header::LoggedMonth { date: first_of_month(day) } };
        match sections.last_mut() {
            Some(sec) if sec.header.as_ref() == Some(&header) => sec.items.push(item),
            _ => sections.push(section(format!("log-{}", sections.len()), Some(header), vec![item])),
        }
    }
    sections
}

fn trash(s: &Snapshot, extra: &Extra) -> Vec<Section> {
    vec![
        section("tasks", None, extra.trashed.iter().map(|t| s.row(t, true, false, true)).collect()),
        section("projects", None, extra.trashed_projects.iter().map(|p| s.project_item(p)).collect()),
    ]
}

fn later_and_logged(s: &Snapshot, later: Vec<&Task>, extra: &Extra) -> Vec<Section> {
    let mut out = vec![];
    if !later.is_empty() {
        let items = if extra.show_later { later.iter().map(|t| s.row(t, false, false, true)).collect() } else { vec![] };
        out.push(section("later", Some(Header::Later { count: later.len(), open: extra.show_later }), items));
    }
    if !extra.logged.is_empty() {
        let items = if extra.show_logged { extra.logged.iter().map(|t| s.row(t, false, false, false)).collect() } else { vec![] };
        out.push(section("logged", Some(Header::Logged { count: extra.logged.len(), open: extra.show_logged }), items));
    }
    out
}

fn project(s: &Snapshot, uid: &str, extra: &Extra, today: NaiveDate) -> Vec<Section> {
    let all: Vec<&Task> = s.tasks.iter().filter(|t| t.project.as_deref() == Some(uid)).collect();
    let now: Vec<&Task> = all.iter().copied().filter(|t| !is_later(t, today)).collect();
    let headings: Vec<&Heading> = s.headings.iter().filter(|h| h.project == uid).collect();
    let known = |h: &Option<String>| h.as_ref().is_some_and(|h| headings.iter().any(|x| &x.uid == h));
    let mut sections =
        vec![section("loose", None, now.iter().filter(|t| !known(&t.heading)).map(|t| s.row(t, false, false, true)).collect())];
    for h in &headings {
        sections.push(section(
            format!("h{}", h.uid),
            Some(Header::Heading { uid: h.uid.clone(), title: h.title.clone() }),
            now.iter().filter(|t| t.heading.as_deref() == Some(&h.uid)).map(|t| s.row(t, false, false, true)).collect(),
        ));
    }
    sections.extend(later_and_logged(s, all.into_iter().filter(|t| is_later(t, today)).collect(), extra));
    sections
}

fn area(s: &Snapshot, uid: &str, extra: &Extra, today: NaiveDate) -> Vec<Section> {
    let all: Vec<&Task> = s.tasks.iter().filter(|t| t.area.as_deref() == Some(uid) && t.project.is_none()).collect();
    let projects = s.projects.iter().filter(|p| p.area.as_deref() == Some(uid)).map(|p| s.project_item(p)).collect();
    let mut sections = vec![
        section("tasks", None, all.iter().filter(|t| !is_later(t, today)).map(|t| s.row(t, false, false, true)).collect()),
        section("projects", None, projects),
    ];
    let mut no_logged = extra.clone();
    no_logged.logged.clear();
    sections.extend(later_and_logged(s, all.into_iter().filter(|t| is_later(t, today)).collect(), &no_logged));
    sections
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarProject {
    pub uid: String,
    pub title: String,
    pub progress: f32,
    pub someday: bool,
    pub local: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarArea {
    pub uid: String,
    pub title: String,
    pub collapsed: bool,
    pub local: bool,
    pub projects: Vec<SidebarProject>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sidebar {
    pub inbox: usize,
    pub today: usize,
    pub due: usize,
    pub projects: Vec<SidebarProject>,
    pub areas: Vec<SidebarArea>,
    pub tags: Vec<String>,
}

pub fn sidebar(s: &Snapshot, today: NaiveDate) -> Sidebar {
    let open = || s.tasks.iter().filter(|t| t.is_open());
    let project = |p: &Project| SidebarProject {
        uid: p.uid.clone(),
        title: p.title.clone(),
        progress: s.progress_of(&p.uid),
        someday: p.start == Start::Someday || p.start_date.is_some_and(|d| d > today),
        local: p.local,
    };
    Sidebar {
        inbox: open().filter(|t| t.start == Start::Inbox && t.project.is_none() && t.area.is_none()).count(),
        today: open().filter(|t| is_today(t, today)).count(),
        due: open().filter(|t| t.deadline.is_some_and(|d| d <= today)).count(),
        projects: s.projects.iter().filter(|p| p.area.is_none()).map(project).collect(),
        areas: s
            .areas
            .iter()
            .map(|a| SidebarArea {
                uid: a.uid.clone(),
                title: a.title.clone(),
                collapsed: a.collapsed,
                local: a.local,
                projects: s.projects.iter().filter(|p| p.area.as_deref() == Some(&a.uid)).map(project).collect(),
            })
            .collect(),
        tags: s.tags.iter().map(|t| t.title.clone()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{NewTask, Store};

    fn day(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }

    fn titles(sections: &[Section]) -> Vec<Vec<String>> {
        sections
            .iter()
            .map(|s| {
                s.items
                    .iter()
                    .map(|i| match i {
                        Item::Task(t) => t.title.clone(),
                        Item::Project(p) => p.title.clone(),
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn today_has_this_evening_and_deadlines() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-09");
        s.add_task(NewTask { title: "Morning".into(), when: Some(When::Today), ..Default::default() }, today).unwrap();
        s.add_task(NewTask { title: "Night".into(), when: Some(When::Evening), ..Default::default() }, today).unwrap();
        s.add_task(NewTask { title: "Due".into(), deadline: Some(today), ..Default::default() }, today).unwrap();
        s.add_task(NewTask { title: "Later".into(), when: Some(When::On { date: day("2025-01-12") }), ..Default::default() }, today)
            .unwrap();
        let sections = build(&View::Today, &s.snapshot(&[]).unwrap(), &Extra::default(), today);
        assert_eq!(titles(&sections), vec![vec!["Due", "Morning"], vec!["Night"]]);
        assert_eq!(sections[1].header, Some(Header::Evening));
    }

    #[test]
    fn upcoming_shows_the_next_week_then_months() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-09");
        s.add_task(NewTask { title: "Sunday".into(), when: Some(When::On { date: day("2025-01-12") }), ..Default::default() }, today)
            .unwrap();
        s.add_task(NewTask { title: "Month end".into(), when: Some(When::On { date: day("2025-01-29") }), ..Default::default() }, today)
            .unwrap();
        s.add_task(NewTask { title: "June".into(), deadline: Some(day("2025-03-02")), ..Default::default() }, today).unwrap();
        let sections = build(&View::Upcoming, &s.snapshot(&[]).unwrap(), &Extra::default(), today);
        assert_eq!(sections.len(), 9);
        assert_eq!(titles(&sections)[2], vec!["Sunday"]);
        assert_eq!(sections[7].header, Some(Header::RestOfMonth { date: day("2025-01-01") }));
        assert_eq!(sections[8].header, Some(Header::Month { date: day("2025-03-01") }));
    }

    #[test]
    fn a_ticked_off_to_do_stays_until_the_list_is_left() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-09");
        let a = s.add_task(NewTask { title: "Milk".into(), ..Default::default() }, today).unwrap();
        s.set_status(&[a.clone()], Status::Completed, today).unwrap();
        assert!(titles(&build(&View::Inbox, &s.snapshot(&[]).unwrap(), &Extra::default(), today))[0].is_empty());
        assert_eq!(titles(&build(&View::Inbox, &s.snapshot(&[a]).unwrap(), &Extra::default(), today))[0], vec!["Milk"]);
    }

    #[test]
    fn project_groups_by_heading() {
        let mut s = Store::in_memory().unwrap();
        let today = day("2025-01-09");
        let p = s.add_project(None, "Trip").unwrap();
        let h = s.add_heading(&p, "Packing", None).unwrap();
        s.add_task(NewTask { title: "Book".into(), destination: Some(Destination::Project(p.clone())), ..Default::default() }, today)
            .unwrap();
        s.add_task(NewTask { title: "Socks".into(), destination: Some(Destination::Heading(h)), ..Default::default() }, today).unwrap();
        s.add_task(
            NewTask {
                title: "Visa".into(),
                destination: Some(Destination::Project(p.clone())),
                when: Some(When::Someday),
                ..Default::default()
            },
            today,
        )
        .unwrap();
        let sections = build(&View::Project(p), &s.snapshot(&[]).unwrap(), &Extra::default(), today);
        assert_eq!(titles(&sections), vec![vec!["Book"], vec!["Socks"], vec![]]);
        assert_eq!(sections[2].header, Some(Header::Later { count: 1, open: false }));
    }
}
