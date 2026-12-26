use crate::store::{Result, Store, date, millis};
use chrono::NaiveDate;
use rusqlite::params;
use serde::{Deserialize, Deserializer, Serialize};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFile {
    pub format: i32,
    pub device: String,
    pub written_at: i64,
    pub content: SyncContent,
}

fn only_dates<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<String>, D::Error> {
    Ok(Option::<String>::deserialize(d)?.filter(|s| s.parse::<NaiveDate>().is_ok()))
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncContent {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<SyncArea>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<SyncProject>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<SyncHeading>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<SyncTask>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub checklist: Vec<SyncChecklistItem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<SyncTag>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<SyncLink>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deleted: Vec<SyncDeleted>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncArea {
    pub uid: String,
    pub updated_at: i64,
    pub title: String,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncProject {
    pub uid: String,
    pub updated_at: i64,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    pub start: String,
    #[serde(default, deserialize_with = "only_dates", skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    #[serde(default, deserialize_with = "only_dates", skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<i64>,
    pub sort_order: f64,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncHeading {
    pub uid: String,
    pub updated_at: i64,
    pub project: String,
    pub title: String,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTask {
    pub uid: String,
    pub updated_at: i64,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub start: String,
    #[serde(default, deserialize_with = "only_dates", skip_serializing_if = "Option::is_none")]
    pub start_date: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub evening: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reminder: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeated_from: Option<String>,
    #[serde(default, deserialize_with = "only_dates", skip_serializing_if = "Option::is_none")]
    pub deadline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<i64>,
    pub sort_order: f64,
    pub today_order: f64,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncChecklistItem {
    pub uid: String,
    pub updated_at: i64,
    pub task: String,
    pub title: String,
    pub done: bool,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncTag {
    pub uid: String,
    pub updated_at: i64,
    pub title: String,
    pub sort_order: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLink {
    pub task: String,
    pub tag: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SyncDeleted {
    pub kind: String,
    pub uid: String,
    pub at: i64,
}

pub fn link_uid(task: &str, tag: &str) -> String {
    format!("{task}/{tag}")
}

fn float_text(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let a = v.abs();
    if (1e-3..1e7).contains(&a) {
        let s = format!("{v}");
        return if s.contains('.') { s } else { format!("{s}.0") };
    }
    let s = format!("{v:e}");
    let (mantissa, exp) = s.split_once('e').unwrap();
    let mantissa = if mantissa.contains('.') { mantissa.to_string() } else { format!("{mantissa}.0") };
    format!("{mantissa}E{exp}")
}

fn opt<T: ToString>(v: &Option<T>) -> String {
    v.as_ref().map_or("null".into(), |x| x.to_string())
}

pub trait SyncRow: Clone + PartialEq {
    fn uid(&self) -> String;
    fn updated_at(&self) -> i64;
    // what ties are broken on
    fn text(&self) -> String;
}

impl SyncRow for SyncArea {
    fn uid(&self) -> String {
        self.uid.clone()
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!(
            "SyncArea(uid={}, updatedAt={}, title={}, sortOrder={})",
            self.uid,
            self.updated_at,
            self.title,
            float_text(self.sort_order)
        )
    }
}

impl SyncRow for SyncProject {
    fn uid(&self) -> String {
        self.uid.clone()
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!(
            "SyncProject(uid={}, updatedAt={}, title={}, notes={}, area={}, start={}, startDate={}, deadline={}, status={}, completedAt={}, trashedAt={}, sortOrder={}, createdAt={})",
            self.uid,
            self.updated_at,
            self.title,
            self.notes,
            opt(&self.area),
            self.start,
            opt(&self.start_date),
            opt(&self.deadline),
            self.status,
            opt(&self.completed_at),
            opt(&self.trashed_at),
            float_text(self.sort_order),
            self.created_at
        )
    }
}

impl SyncRow for SyncHeading {
    fn uid(&self) -> String {
        self.uid.clone()
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!(
            "SyncHeading(uid={}, updatedAt={}, project={}, title={}, sortOrder={})",
            self.uid,
            self.updated_at,
            self.project,
            self.title,
            float_text(self.sort_order)
        )
    }
}

impl SyncRow for SyncTask {
    fn uid(&self) -> String {
        self.uid.clone()
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!(
            "SyncTask(uid={}, updatedAt={}, title={}, notes={}, start={}, startDate={}, evening={}, reminder={}, repeat={}, repeatedFrom={}, deadline={}, project={}, heading={}, area={}, status={}, completedAt={}, trashedAt={}, sortOrder={}, todayOrder={}, createdAt={})",
            self.uid,
            self.updated_at,
            self.title,
            self.notes,
            self.start,
            opt(&self.start_date),
            self.evening,
            opt(&self.reminder),
            opt(&self.repeat),
            opt(&self.repeated_from),
            opt(&self.deadline),
            opt(&self.project),
            opt(&self.heading),
            opt(&self.area),
            self.status,
            opt(&self.completed_at),
            opt(&self.trashed_at),
            float_text(self.sort_order),
            float_text(self.today_order),
            self.created_at
        )
    }
}

impl SyncRow for SyncChecklistItem {
    fn uid(&self) -> String {
        self.uid.clone()
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!(
            "SyncChecklistItem(uid={}, updatedAt={}, task={}, title={}, done={}, sortOrder={})",
            self.uid,
            self.updated_at,
            self.task,
            self.title,
            self.done,
            float_text(self.sort_order)
        )
    }
}

impl SyncRow for SyncTag {
    fn uid(&self) -> String {
        self.uid.clone()
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!("SyncTag(uid={}, updatedAt={}, title={}, sortOrder={})", self.uid, self.updated_at, self.title, float_text(self.sort_order))
    }
}

impl SyncRow for SyncLink {
    fn uid(&self) -> String {
        link_uid(&self.task, &self.tag)
    }
    fn updated_at(&self) -> i64 {
        self.updated_at
    }
    fn text(&self) -> String {
        format!("SyncLink(task={}, tag={}, updatedAt={})", self.task, self.tag, self.updated_at)
    }
}

// UTF-16, so a tie goes the same way on every device
fn newer<T: SyncRow>(a: &T, b: &T) -> bool {
    match a.updated_at().cmp(&b.updated_at()) {
        Ordering::Greater => true,
        Ordering::Less => false,
        Ordering::Equal => a.text().encode_utf16().cmp(b.text().encode_utf16()) == Ordering::Greater,
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merge {
    pub upsert: SyncContent,
    pub delete: Vec<SyncDeleted>,
    pub rename_tags: HashMap<String, String>,
}

impl Merge {
    pub fn is_empty(&self) -> bool {
        self.upsert == SyncContent::default() && self.delete.is_empty() && self.rename_tags.is_empty()
    }
}

pub fn merge(local: &SyncContent, others: &[SyncContent]) -> Merge {
    let all: Vec<&SyncContent> = std::iter::once(local).chain(others.iter()).collect();
    let mut deleted_at: HashMap<(String, String), i64> = HashMap::new();
    for d in all.iter().flat_map(|c| &c.deleted) {
        let key = (d.kind.clone(), d.uid.clone());
        if d.at > *deleted_at.get(&key).unwrap_or(&i64::MIN) {
            deleted_at.insert(key, d.at);
        }
    }
    let mut delete: Vec<SyncDeleted> = vec![];

    fn pick<T: SyncRow>(
        kind: &str,
        mine: Vec<T>,
        everyone: Vec<T>,
        deleted_at: &HashMap<(String, String), i64>,
        delete: &mut Vec<SyncDeleted>,
    ) -> Vec<T> {
        let mine: HashMap<String, T> = mine.into_iter().map(|r| (r.uid(), r)).collect();
        let mut best: HashMap<String, T> = HashMap::new();
        for row in everyone {
            let uid = row.uid();
            match best.get(&uid) {
                Some(current) if !newer(&row, current) => {}
                _ => {
                    best.insert(uid, row);
                }
            }
        }
        let mut uids: Vec<&String> = best.keys().collect();
        uids.sort();
        let mut upsert = vec![];
        for uid in uids {
            let row = &best[uid];
            match deleted_at.get(&(kind.to_string(), uid.clone())) {
                Some(&gone) if gone >= row.updated_at() => {
                    if mine.contains_key(uid) {
                        delete.push(SyncDeleted { kind: kind.into(), uid: uid.clone(), at: gone });
                    }
                }
                _ => {
                    if mine.get(uid) != Some(row) {
                        upsert.push(row.clone());
                    }
                }
            }
        }
        upsert
    }

    macro_rules! rows {
        ($field:ident) => {
            (local.$field.clone(), all.iter().flat_map(|c| c.$field.clone()).collect::<Vec<_>>())
        };
    }

    let (mine_tags, all_tags) = rows!(tags);
    let tags = pick("tag", mine_tags, all_tags, &deleted_at, &mut delete);
    let kept_local: Vec<SyncTag> =
        local.tags.iter().filter(|t| !delete.iter().any(|d| d.kind == "tag" && d.uid == t.uid)).cloned().collect();
    let aliases = tag_aliases(&kept_local, &tags);
    let rename_tags: HashMap<String, String> =
        local.tags.iter().filter_map(|t| aliases.get(&t.uid).map(|to| (t.uid.clone(), to.clone()))).collect();

    let kept = |l: &SyncLink| SyncLink { tag: aliases.get(&l.tag).cloned().unwrap_or_else(|| l.tag.clone()), ..l.clone() };
    let link_deletions: Vec<((String, String), i64)> =
        deleted_at.iter().filter(|((kind, _), _)| kind == "link").map(|(k, v)| (k.clone(), *v)).collect();
    for ((_, uid), at) in link_deletions {
        let (task, tag) = uid.split_once('/').unwrap_or((uid.as_str(), ""));
        let key = ("link".to_string(), link_uid(task, aliases.get(tag).map_or(tag, |s| s.as_str())));
        if at > *deleted_at.get(&key).unwrap_or(&i64::MIN) {
            deleted_at.insert(key, at);
        }
    }
    let links = pick(
        "link",
        local.links.iter().map(kept).collect(),
        all.iter().flat_map(|c| c.links.iter().map(kept)).collect(),
        &deleted_at,
        &mut delete,
    );
    let mine_links: HashSet<String> = local.links.iter().map(|l| kept(l).uid()).collect();

    let (m, a) = rows!(areas);
    let areas = pick("area", m, a, &deleted_at, &mut delete);
    let (m, a) = rows!(projects);
    let projects = pick("project", m, a, &deleted_at, &mut delete);
    let (m, a) = rows!(headings);
    let headings = pick("heading", m, a, &deleted_at, &mut delete);
    let (m, a) = rows!(tasks);
    let tasks = pick("task", m, a, &deleted_at, &mut delete);
    let (m, a) = rows!(checklist);
    let checklist = pick("checklist", m, a, &deleted_at, &mut delete);

    let mut seen = HashSet::new();
    delete.retain(|d| seen.insert(d.clone()));
    Merge {
        upsert: SyncContent {
            areas,
            projects,
            headings,
            tasks,
            checklist,
            tags: tags.into_iter().filter(|t| !aliases.contains_key(&t.uid)).collect(),
            links: links.into_iter().filter(|l| !mine_links.contains(&l.uid())).collect(),
            deleted: vec![],
        },
        delete,
        rename_tags,
    }
}

// tag names are unique, the lower uid wins
fn tag_aliases(local: &[SyncTag], incoming: &[SyncTag]) -> HashMap<String, String> {
    let mut by_uid: HashMap<&str, &SyncTag> = HashMap::new();
    for t in local.iter().chain(incoming) {
        by_uid.insert(&t.uid, t);
    }
    let mut by_name: HashMap<String, Vec<&str>> = HashMap::new();
    for t in by_uid.values() {
        by_name.entry(t.title.trim().to_lowercase()).or_default().push(&t.uid);
    }
    let mut out = HashMap::new();
    for uids in by_name.values().filter(|u| u.len() > 1) {
        let keep = uids.iter().min().unwrap();
        for uid in uids.iter().filter(|u| *u != keep) {
            out.insert(uid.to_string(), keep.to_string());
        }
    }
    out
}

impl Store {
    pub fn sync_content(&self) -> Result<SyncContent> {
        let c = &self.conn;
        let strings = |sql: &str| -> Result<Vec<(String, i64, String, f64)>> {
            let mut stmt = c.prepare(sql)?;
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect()
        };
        let areas = strings("SELECT uid, updated_at, title, sort_order FROM areas")?
            .into_iter()
            .map(|(uid, updated_at, title, sort_order)| SyncArea { uid, updated_at, title, sort_order })
            .collect();
        let tags = strings("SELECT uid, updated_at, title, sort_order FROM tags")?
            .into_iter()
            .map(|(uid, updated_at, title, sort_order)| SyncTag { uid, updated_at, title, sort_order })
            .collect();
        let projects = {
            let mut stmt = c.prepare(
                "SELECT uid, updated_at, title, notes, area, start, start_date, deadline, status, completed_at, trashed_at, sort_order, created_at FROM projects",
            )?;
            stmt.query_map([], |r| {
                Ok(SyncProject {
                    uid: r.get(0)?,
                    updated_at: r.get(1)?,
                    title: r.get(2)?,
                    notes: r.get(3)?,
                    area: r.get(4)?,
                    start: r.get(5)?,
                    start_date: date(r, 6)?.map(|d| d.to_string()),
                    deadline: date(r, 7)?.map(|d| d.to_string()),
                    status: r.get(8)?,
                    completed_at: millis(r, 9)?,
                    trashed_at: millis(r, 10)?,
                    sort_order: r.get(11)?,
                    created_at: millis(r, 12)?.unwrap_or(0),
                })
            })?
            .collect::<Result<_>>()?
        };
        let headings = {
            let mut stmt = c.prepare("SELECT uid, updated_at, project, title, sort_order FROM headings")?;
            stmt.query_map([], |r| {
                Ok(SyncHeading { uid: r.get(0)?, updated_at: r.get(1)?, project: r.get(2)?, title: r.get(3)?, sort_order: r.get(4)? })
            })?
            .collect::<Result<_>>()?
        };
        let tasks = {
            let mut stmt = c.prepare(
                "SELECT uid, updated_at, title, notes, start, start_date, evening, reminder, repeat, repeated_from, deadline, project,
                 heading, area, status, completed_at, trashed_at, sort_order, today_order, created_at FROM tasks",
            )?;
            stmt.query_map([], |r| {
                Ok(SyncTask {
                    uid: r.get(0)?,
                    updated_at: r.get(1)?,
                    title: r.get(2)?,
                    notes: r.get(3)?,
                    start: r.get(4)?,
                    start_date: date(r, 5)?.map(|d| d.to_string()),
                    evening: r.get(6)?,
                    reminder: r.get(7)?,
                    repeat: r.get(8)?,
                    repeated_from: r.get(9)?,
                    deadline: date(r, 10)?.map(|d| d.to_string()),
                    project: r.get(11)?,
                    heading: r.get(12)?,
                    area: r.get(13)?,
                    status: r.get(14)?,
                    completed_at: millis(r, 15)?,
                    trashed_at: millis(r, 16)?,
                    sort_order: r.get(17)?,
                    today_order: r.get(18)?,
                    created_at: millis(r, 19)?.unwrap_or(0),
                })
            })?
            .collect::<Result<_>>()?
        };
        let checklist = {
            let mut stmt = c.prepare("SELECT uid, updated_at, task, title, done, sort_order FROM checklist")?;
            stmt.query_map([], |r| {
                Ok(SyncChecklistItem {
                    uid: r.get(0)?,
                    updated_at: r.get(1)?,
                    task: r.get(2)?,
                    title: r.get(3)?,
                    done: r.get(4)?,
                    sort_order: r.get(5)?,
                })
            })?
            .collect::<Result<_>>()?
        };
        let links = {
            let mut stmt = c.prepare("SELECT task, tag, updated_at FROM task_tags")?;
            stmt.query_map([], |r| Ok(SyncLink { task: r.get(0)?, tag: r.get(1)?, updated_at: r.get(2)? }))?.collect::<Result<_>>()?
        };
        let deleted = {
            let mut stmt = c.prepare("SELECT kind, uid, deleted_at FROM tombstones")?;
            stmt.query_map([], |r| Ok(SyncDeleted { kind: r.get(0)?, uid: r.get(1)?, at: r.get(2)? }))?.collect::<Result<_>>()?
        };
        Ok(SyncContent { areas, projects, headings, tasks, checklist, tags, links, deleted })
    }

    pub fn forget_deleted_before(&self, before: i64) -> Result<()> {
        self.conn.execute("DELETE FROM tombstones WHERE deleted_at < ?1", [before])?;
        Ok(())
    }

    fn exists(&self, table: &str, uid: &Option<String>) -> Result<Option<String>> {
        let Some(uid) = uid else { return Ok(None) };
        let n: i64 = self.conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE uid = ?1"), [uid], |r| r.get(0))?;
        Ok((n > 0).then(|| uid.clone()))
    }

    // parents first
    pub fn apply(&self, m: &Merge) -> Result<()> {
        self.forget_history();
        let c = &self.conn;
        for (from, to) in &m.rename_tags {
            c.execute("UPDATE tags SET uid = ?2 WHERE uid = ?1", params![from, to])?;
        }
        for r in &m.upsert.areas {
            c.execute(
                "INSERT INTO areas (uid, title, sort_order, updated_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(uid) DO UPDATE SET title = excluded.title, sort_order = excluded.sort_order, updated_at = excluded.updated_at",
                params![r.uid, r.title, r.sort_order, r.updated_at],
            )?;
        }
        for r in &m.upsert.projects {
            let area = self.exists("areas", &r.area)?;
            c.execute(
                "INSERT INTO projects (uid, title, notes, area, start, start_date, deadline, status, completed_at, trashed_at, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(uid) DO UPDATE SET title = excluded.title, notes = excluded.notes, area = excluded.area, start = excluded.start,
                 start_date = excluded.start_date, deadline = excluded.deadline, status = excluded.status, completed_at = excluded.completed_at,
                 trashed_at = excluded.trashed_at, sort_order = excluded.sort_order, created_at = excluded.created_at, updated_at = excluded.updated_at",
                params![
                    r.uid,
                    r.title,
                    r.notes,
                    area,
                    r.start,
                    r.start_date,
                    r.deadline,
                    r.status,
                    r.completed_at,
                    r.trashed_at,
                    r.sort_order,
                    r.created_at,
                    r.updated_at
                ],
            )?;
        }
        for r in &m.upsert.headings {
            if self.exists("projects", &Some(r.project.clone()))?.is_none() {
                continue;
            }
            c.execute(
                "INSERT INTO headings (uid, project, title, sort_order, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(uid) DO UPDATE SET project = excluded.project, title = excluded.title, sort_order = excluded.sort_order,
                 updated_at = excluded.updated_at",
                params![r.uid, r.project, r.title, r.sort_order, r.updated_at],
            )?;
        }
        for r in &m.upsert.tags {
            c.execute(
                "INSERT INTO tags (uid, title, sort_order, updated_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(uid) DO UPDATE SET title = excluded.title, sort_order = excluded.sort_order, updated_at = excluded.updated_at",
                params![r.uid, r.title, r.sort_order, r.updated_at],
            )?;
        }
        // oldest first, so a repeat's previous round is already there
        let mut tasks: Vec<&SyncTask> = m.upsert.tasks.iter().collect();
        tasks.sort_by_key(|t| t.created_at);
        for r in tasks {
            let project = self.exists("projects", &r.project)?;
            let heading = self.exists("headings", &r.heading)?;
            let area = self.exists("areas", &r.area)?;
            let repeated_from = self.exists("tasks", &r.repeated_from)?;
            c.execute(
                "INSERT INTO tasks (uid, title, notes, start, start_date, evening, reminder, repeat, repeated_from, deadline, project, heading, area,
                 status, completed_at, trashed_at, sort_order, today_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
                 ON CONFLICT(uid) DO UPDATE SET title = excluded.title, notes = excluded.notes, start = excluded.start, start_date = excluded.start_date,
                 evening = excluded.evening, reminder = excluded.reminder, repeat = excluded.repeat, repeated_from = excluded.repeated_from,
                 deadline = excluded.deadline, project = excluded.project, heading = excluded.heading, area = excluded.area, status = excluded.status,
                 completed_at = excluded.completed_at, trashed_at = excluded.trashed_at, sort_order = excluded.sort_order,
                 today_order = excluded.today_order, created_at = excluded.created_at, updated_at = excluded.updated_at",
                params![
                    r.uid,
                    r.title,
                    r.notes,
                    r.start,
                    r.start_date,
                    r.evening,
                    r.reminder,
                    r.repeat,
                    repeated_from,
                    r.deadline,
                    project,
                    heading,
                    area,
                    r.status,
                    r.completed_at,
                    r.trashed_at,
                    r.sort_order,
                    r.today_order,
                    r.created_at,
                    r.updated_at
                ],
            )?;
        }
        for r in &m.upsert.checklist {
            if self.exists("tasks", &Some(r.task.clone()))?.is_none() {
                continue;
            }
            c.execute(
                "INSERT INTO checklist (uid, task, title, done, sort_order, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(uid) DO UPDATE SET task = excluded.task, title = excluded.title, done = excluded.done,
                 sort_order = excluded.sort_order, updated_at = excluded.updated_at",
                params![r.uid, r.task, r.title, r.done, r.sort_order, r.updated_at],
            )?;
        }
        for r in &m.upsert.links {
            if self.exists("tasks", &Some(r.task.clone()))?.is_none() || self.exists("tags", &Some(r.tag.clone()))?.is_none() {
                continue;
            }
            c.execute("INSERT OR IGNORE INTO task_tags (task, tag, updated_at) VALUES (?1, ?2, ?3)", params![r.task, r.tag, r.updated_at])?;
        }
        let order = ["link", "checklist", "task", "heading", "project", "area", "tag"];
        for kind in order {
            for d in m.delete.iter().filter(|d| d.kind == kind) {
                if kind == "link" {
                    let (task, tag) = d.uid.split_once('/').unwrap_or((d.uid.as_str(), ""));
                    c.execute("DELETE FROM task_tags WHERE task = ?1 AND tag = ?2", params![task, tag])?;
                } else {
                    let table = crate::db::SYNCED.iter().find(|(_, k)| *k == kind).unwrap().0;
                    c.execute(&format!("DELETE FROM {table} WHERE uid = ?1"), [&d.uid])?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lists::{Extra, Item, View, build};
    use crate::model::{Status, When};
    use crate::store::NewTask;

    fn task(uid: &str, title: &str, at: i64) -> SyncTask {
        SyncTask {
            uid: uid.into(),
            updated_at: at,
            title: title.into(),
            notes: String::new(),
            start: "INBOX".into(),
            start_date: None,
            evening: false,
            reminder: None,
            repeat: None,
            repeated_from: None,
            deadline: None,
            project: None,
            heading: None,
            area: None,
            status: "OPEN".into(),
            completed_at: None,
            trashed_at: None,
            sort_order: 0.0,
            today_order: 0.0,
            created_at: 0,
        }
    }

    fn tag(uid: &str, title: &str) -> SyncTag {
        SyncTag { uid: uid.into(), updated_at: 1, title: title.into(), sort_order: 0.0 }
    }

    fn link(task: &str, tag: &str, at: i64) -> SyncLink {
        SyncLink { task: task.into(), tag: tag.into(), updated_at: at }
    }

    fn deleted(kind: &str, uid: &str, at: i64) -> SyncDeleted {
        SyncDeleted { kind: kind.into(), uid: uid.into(), at }
    }

    fn tasks(t: Vec<SyncTask>) -> SyncContent {
        SyncContent { tasks: t, ..Default::default() }
    }

    #[test]
    fn a_newer_edit_from_another_device_wins() {
        let local = tasks(vec![task("a", "Buy milk", 10)]);
        let other = tasks(vec![task("a", "Buy oat milk", 20)]);
        assert_eq!(merge(&local, &[other]).upsert.tasks, vec![task("a", "Buy oat milk", 20)]);
    }

    #[test]
    fn an_older_edit_from_another_device_changes_nothing() {
        let local = tasks(vec![task("a", "Buy oat milk", 20)]);
        let other = tasks(vec![task("a", "Buy milk", 10)]);
        assert!(merge(&local, &[other]).is_empty());
    }

    #[test]
    fn new_rows_come_over() {
        let other = tasks(vec![task("b", "Call the dentist", 5)]);
        assert_eq!(merge(&SyncContent::default(), &[other]).upsert.tasks, vec![task("b", "Call the dentist", 5)]);
    }

    #[test]
    fn a_deletion_wins_over_older_edits() {
        let local = tasks(vec![task("a", "Buy milk", 10)]);
        let other = SyncContent { deleted: vec![deleted("task", "a", 15)], ..Default::default() };
        assert_eq!(merge(&local, &[other]).delete, vec![deleted("task", "a", 15)]);
    }

    #[test]
    fn an_edit_after_a_deletion_brings_the_row_back() {
        let local = SyncContent { deleted: vec![deleted("task", "a", 15)], ..Default::default() };
        let other = tasks(vec![task("a", "Buy milk", 20)]);
        assert_eq!(merge(&local, &[other]).upsert.tasks, vec![task("a", "Buy milk", 20)]);
    }

    #[test]
    fn a_deleted_row_from_a_stale_device_stays_deleted() {
        let stale = tasks(vec![task("a", "Buy milk", 10)]);
        let other = SyncContent { deleted: vec![deleted("task", "a", 15)], ..Default::default() };
        let local = SyncContent { deleted: vec![deleted("task", "a", 15)], ..Default::default() };
        assert!(merge(&local, &[stale, other]).is_empty());
    }

    #[test]
    fn the_order_of_the_other_devices_doesnt_matter() {
        let one = tasks(vec![task("a", "One", 10), task("b", "Two", 30)]);
        let two = tasks(vec![task("a", "Three", 20), task("b", "Four", 25)]);
        let forward = merge(&SyncContent::default(), &[one.clone(), two.clone()]).upsert.tasks;
        let backward = merge(&SyncContent::default(), &[two, one]).upsert.tasks;
        assert_eq!(forward, backward);
        assert_eq!(forward, vec![task("a", "Three", 20), task("b", "Two", 30)]);
    }

    #[test]
    fn a_tie_is_broken_the_same_way_on_both_devices() {
        let mine = tasks(vec![task("a", "Mine", 10)]);
        let theirs = tasks(vec![task("a", "Theirs", 10)]);
        let here = merge(&mine, &[theirs.clone()]).upsert.tasks.first().cloned().unwrap_or(mine.tasks[0].clone());
        let there = merge(&theirs, &[mine.clone()]).upsert.tasks.first().cloned().unwrap_or(theirs.tasks[0].clone());
        assert_eq!(here, there);
        assert_eq!(here.title, "Theirs");
    }

    #[test]
    fn two_tags_with_the_same_name_become_one() {
        let local = SyncContent { tags: vec![tag("b2", "Errand")], links: vec![link("t1", "b2", 1)], ..Default::default() };
        let other = SyncContent { tags: vec![tag("a1", "errand")], links: vec![link("t2", "a1", 1)], ..Default::default() };
        let here = merge(&local, &[other.clone()]);
        assert_eq!(here.rename_tags, HashMap::from([("b2".to_string(), "a1".to_string())]));
        assert_eq!(here.upsert.tags, vec![tag("a1", "errand")]);
        assert_eq!(here.upsert.links, vec![link("t2", "a1", 1)]);

        let there = merge(&other, &[local]);
        assert!(there.rename_tags.is_empty());
        assert!(there.upsert.tags.is_empty());
        assert_eq!(there.upsert.links, vec![link("t1", "a1", 1)]);
    }

    #[test]
    fn a_removed_tag_comes_off_on_the_other_device() {
        let local = SyncContent { tags: vec![tag("x", "Phone")], links: vec![link("t1", "x", 5)], ..Default::default() };
        let other = SyncContent { tags: vec![tag("x", "Phone")], deleted: vec![deleted("link", "t1/x", 9)], ..Default::default() };
        assert_eq!(merge(&local, &[other]).delete, vec![deleted("link", "t1/x", 9)]);
    }

    #[test]
    fn merging_what_was_just_merged_changes_nothing() {
        let local = tasks(vec![task("a", "Buy milk", 10)]);
        let other = tasks(vec![task("a", "Buy oat milk", 20), task("b", "Call", 5)]);
        let first = merge(&local, &[other.clone()]);
        let after = tasks(vec![task("a", "Buy oat milk", 20), task("b", "Call", 5)]);
        assert!(merge(&after, &[other]).is_empty());
        assert_eq!(first.upsert.tasks.len(), 2);
    }

    #[test]
    fn rows_from_another_device_keep_their_timestamp() {
        let s = Store::in_memory().unwrap();
        let other = SyncContent {
            tasks: vec![task("t1", "Milk", 7)],
            tags: vec![tag("x", "Errand")],
            links: vec![link("t1", "x", 0)],
            ..Default::default()
        };
        s.apply(&merge(&s.sync_content().unwrap(), &[other.clone()])).unwrap();
        let mut here = s.sync_content().unwrap();
        here.deleted.clear();
        assert_eq!(here, other);
    }

    #[test]
    fn floats_print_with_a_point_or_an_exponent() {
        assert_eq!(float_text(0.0), "0.0");
        assert_eq!(float_text(-3.0), "-3.0");
        assert_eq!(float_text(1.5), "1.5");
        assert_eq!(float_text(12345678.0), "1.2345678E7");
        assert_eq!(float_text(0.0001), "1.0E-4");
    }

    #[test]
    fn reads_a_file_with_fields_it_doesnt_know() {
        let json = r#"{"format":1,"device":"abc","writtenAt":5,"content":{"tasks":[{"uid":"t","updatedAt":3,"title":"Milk","start":"INBOX","status":"OPEN","sortOrder":-1.0,"todayOrder":0.0,"createdAt":1,"someNewField":true}],"deleted":[{"kind":"task","uid":"x","at":2}]}}"#;
        let file: SyncFile = serde_json::from_str(json).unwrap();
        assert_eq!(file.content.tasks[0].title, "Milk");
        assert_eq!(file.content.deleted, vec![deleted("task", "x", 2)]);
        let back = serde_json::to_string(&file).unwrap();
        assert!(!back.contains("\"notes\""));
        assert!(back.contains("\"format\":1"));
    }

    #[test]
    fn a_round_trip_through_the_database_is_stable() {
        let mut a = Store::in_memory().unwrap();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 10, 30).unwrap();
        let uid = a
            .add_task(
                crate::store::NewTask {
                    title: "Milk".into(),
                    tags: vec!["Errand".into()],
                    checklist: vec!["Oat".into()],
                    ..Default::default()
                },
                today,
            )
            .unwrap();
        let content = a.sync_content().unwrap();
        let b = Store::in_memory().unwrap();
        let m = merge(&b.sync_content().unwrap(), &[content.clone()]);
        b.apply(&m).unwrap();
        let mut copied = b.sync_content().unwrap();
        copied.deleted.clear();
        let mut original = content;
        original.deleted.clear();
        assert_eq!(copied, original);
        a.trash(&[uid.clone()]).unwrap();
        a.empty_trash().unwrap();
        assert!(a.sync_content().unwrap().deleted.iter().any(|d| d.kind == "task" && d.uid == uid));
    }

    #[test]
    fn a_bad_date_hides_nothing_and_stays_out_of_the_sync_file() {
        let today = "2026-12-16".parse().unwrap();
        let mut s = Store::in_memory().unwrap();
        let new = |title: &str| NewTask { title: title.into(), when: Some(When::Today), ..Default::default() };
        let good = s.add_task(new("Good"), today).unwrap();
        let bad = s.add_task(new("Bad"), today).unwrap();
        let done = s.add_task(new("Done"), today).unwrap();
        s.set_status(&[done.clone()], Status::Completed, today).unwrap();
        let project = s.add_project(None, "Cabin").unwrap();
        for date in ["16/12/2026", "2026-12-16 10:00", ""] {
            s.conn.execute("UPDATE tasks SET start_date = ?1, deadline = ?1 WHERE uid = ?2", [date, &bad]).unwrap();
            s.conn.execute("UPDATE projects SET deadline = ?1 WHERE uid = ?2", [date, &project]).unwrap();
            s.conn.execute("UPDATE tasks SET completed_at = datetime('now') WHERE uid = ?1", [&done]).unwrap();
            let uids = |s: &Store, view| -> Vec<String> {
                let extra = Extra { logged: s.logged(None, 500).unwrap(), ..Default::default() };
                let items = build(&view, &s.snapshot(&[]).unwrap(), &extra, today).into_iter().flat_map(|s| s.items);
                items.filter_map(|i| if let Item::Task(t) = i { Some(t.uid) } else { None }).collect()
            };
            assert_eq!(uids(&s, View::Today), [good.clone()]);
            assert!(uids(&s, View::Anytime).contains(&bad));
            assert_eq!(uids(&s, View::Logbook), [done.clone()]);
            let content = s.sync_content().unwrap();
            assert_eq!(content.tasks.iter().find(|t| t.uid == bad).unwrap().start_date, None);
            assert_eq!(content.projects[0].deadline, None);
        }
    }

    #[test]
    fn a_bad_date_from_another_device_is_left_out() {
        let mut file = serde_json::to_value(task("t1", "Call", 5)).unwrap();
        file["startDate"] = "16/12/2026".into();
        file["deadline"] = "2026-12-18".into();
        let read: SyncTask = serde_json::from_value(file).unwrap();
        assert_eq!((read.start_date, read.deadline.as_deref()), (None, Some("2026-12-18")));
    }
}
