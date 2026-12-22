use chrono::{DateTime, NaiveDate, SecondsFormat};
use rydd_core::Store;
use rydd_core::model::{Start, Status, Task};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Todo {
    id: String,
    title: String,
    notes: String,
    status: &'static str,
    inbox: bool,
    project: Option<String>,
    area: Option<String>,
    date: Option<NaiveDate>,
    evening: bool,
    someday: bool,
    reminder: Option<String>,
    deadline: Option<NaiveDate>,
    tags: Vec<String>,
    checklist: Vec<Item>,
    completed_at: Option<String>,
}

#[derive(Serialize)]
struct Item {
    title: String,
    done: bool,
}

fn todo(store: &Store, t: &Task) -> rydd_core::store::Result<Todo> {
    let project = t.project.as_ref().map(|uid| store.project(uid)).transpose()?.flatten();
    let area = t.area.as_ref().map(|uid| store.areas().map(|all| all.into_iter().find(|a| &a.uid == uid))).transpose()?.flatten();
    Ok(Todo {
        id: t.uid.clone(),
        title: t.title.clone(),
        notes: t.notes.clone(),
        status: match t.status {
            Status::Open => "open",
            Status::Completed => "completed",
            Status::Canceled => "canceled",
        },
        inbox: t.start == Start::Inbox && t.project.is_none() && t.area.is_none(),
        project: project.map(|p| p.title),
        area: area.map(|a| a.title),
        date: t.start_date,
        evening: t.evening,
        someday: t.start == Start::Someday,
        reminder: t.reminder.clone(),
        deadline: t.deadline,
        tags: store.task_tags(&t.uid)?,
        checklist: store.checklist(&t.uid)?.into_iter().map(|i| Item { title: i.title, done: i.done }).collect(),
        completed_at: t.completed_at.and_then(DateTime::from_timestamp_millis).map(|d| d.to_rfc3339_opts(SecondsFormat::Secs, true)),
    })
}

fn text(value: &impl Serialize) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default() + "\n"
}

pub fn list(store: &Store, tasks: &[Task]) -> rydd_core::store::Result<String> {
    Ok(text(&tasks.iter().map(|t| todo(store, t)).collect::<Result<Vec<_>, _>>()?))
}

pub fn one(store: &Store, t: &Task) -> rydd_core::store::Result<String> {
    Ok(text(&todo(store, t)?))
}
