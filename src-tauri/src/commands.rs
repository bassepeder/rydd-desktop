use chrono::NaiveDate;
use rydd_core::Store;
use rydd_core::dates::{DateParser, Suggestion};
use rydd_core::lists::{self, Section, Sidebar, View};
use rydd_core::model::{Area, Destination, Project, Status, Task, When};
use rydd_core::repeat::RepeatRule;
use rydd_core::store::{NewTask, TaskDetail};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct Db(pub Mutex<Store>);

type Res<T> = Result<T, String>;

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

fn write<T>(app: &AppHandle, db: &State<Db>, f: impl FnOnce(&mut Store) -> rusqlite::Result<T>) -> Res<T> {
    let out = db.0.lock().unwrap().record(f).map_err(err)?;
    changed(app);
    Ok(out)
}

// not a step to undo, the text field undoes typing itself
fn edit<T>(app: &AppHandle, db: &State<Db>, f: impl FnOnce(&mut Store) -> rusqlite::Result<T>) -> Res<T> {
    let out = f(&mut db.0.lock().unwrap()).map_err(err)?;
    changed(app);
    Ok(out)
}

fn changed(app: &AppHandle) {
    let _ = app.emit("changed", ());
    crate::sync::soon(app);
}

// something else can write to the database too
pub fn watch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let elsewhere = app.state::<Db>().0.lock().unwrap().changed_elsewhere();
            if elsewhere.unwrap_or(false) {
                changed(&app);
            }
        }
    });
}

#[tauri::command]
pub fn undo(app: AppHandle, db: State<Db>) -> Res<()> {
    if db.0.lock().unwrap().undo().map_err(err)? {
        changed(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn redo(app: AppHandle, db: State<Db>) -> Res<()> {
    if db.0.lock().unwrap().redo().map_err(err)? {
        changed(&app);
    }
    Ok(())
}

#[tauri::command]
pub fn sidebar(db: State<Db>) -> Res<Sidebar> {
    let store = db.0.lock().unwrap();
    Ok(lists::sidebar(&store.snapshot(&[]).map_err(err)?, today()))
}

#[tauri::command]
pub fn list(db: State<Db>, view: View, keep: Vec<String>, show_later: bool, show_logged: bool) -> Res<Vec<Section>> {
    db.0.lock().unwrap().list(&view, &keep, show_later, show_logged, today()).map_err(err)
}

#[tauri::command]
pub fn detail(db: State<Db>, uid: String) -> Res<Option<TaskDetail>> {
    db.0.lock().unwrap().detail(&uid).map_err(err)
}

#[tauri::command]
pub fn project(db: State<Db>, uid: String) -> Res<Option<Project>> {
    db.0.lock().unwrap().project(&uid).map_err(err)
}

#[tauri::command]
pub fn area(db: State<Db>, uid: String) -> Res<Option<Area>> {
    Ok(db.0.lock().unwrap().areas().map_err(err)?.into_iter().find(|a| a.uid == uid))
}

#[tauri::command]
pub fn search(db: State<Db>, query: String) -> Res<Vec<Task>> {
    db.0.lock().unwrap().search(&query).map_err(err)
}

#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> Res<()> {
    use tauri_plugin_opener::OpenerExt;
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Ok(());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn print_list(window: tauri::WebviewWindow) -> Res<()> {
    window.print().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_settings(app: AppHandle) -> Res<()> {
    crate::settings::open(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn all_tags(db: State<Db>) -> Res<Vec<String>> {
    Ok(db.0.lock().unwrap().tags().map_err(err)?.into_iter().map(|t| t.title).collect())
}

#[tauri::command]
pub fn add_task(app: AppHandle, db: State<Db>, task: NewTask) -> Res<String> {
    write(&app, &db, |s| s.add_task(task, today()))
}

#[tauri::command]
pub fn set_title(app: AppHandle, db: State<Db>, uid: String, title: String) -> Res<()> {
    edit(&app, &db, |s| s.set_title(&uid, &title))
}

#[tauri::command]
pub fn set_notes(app: AppHandle, db: State<Db>, uid: String, notes: String) -> Res<()> {
    edit(&app, &db, |s| s.set_notes(&uid, &notes))
}

#[tauri::command]
pub fn schedule(app: AppHandle, db: State<Db>, uids: Vec<String>, when: Option<When>, reminder: Option<String>) -> Res<()> {
    write(&app, &db, |s| {
        s.schedule(&uids, when, today())?;
        s.set_reminder(&uids, reminder.as_deref())
    })
}

#[tauri::command]
pub fn set_deadline(app: AppHandle, db: State<Db>, uids: Vec<String>, deadline: Option<NaiveDate>) -> Res<()> {
    write(&app, &db, |s| s.set_deadline(&uids, deadline))
}

#[tauri::command]
pub fn set_repeat(app: AppHandle, db: State<Db>, uids: Vec<String>, repeat: Option<String>) -> Res<()> {
    let rule = repeat.as_deref().map(|r| RepeatRule::decode(r).ok_or("not a repeat rule")).transpose()?;
    write(&app, &db, |s| s.set_repeat(&uids, rule.as_ref(), today()))
}

#[tauri::command]
pub fn set_status(app: AppHandle, db: State<Db>, uids: Vec<String>, status: Status) -> Res<()> {
    write(&app, &db, |s| s.set_status(&uids, status, today()))
}

#[tauri::command]
pub fn move_tasks(app: AppHandle, db: State<Db>, uids: Vec<String>, destination: Destination) -> Res<()> {
    write(&app, &db, |s| s.move_to(&uids, &destination))
}

#[tauri::command]
pub fn reorder(
    app: AppHandle,
    db: State<Db>,
    orders: Vec<(String, f64)>,
    in_today: bool,
    evening: Option<bool>,
    heading: Option<String>,
    set_heading: bool,
    date: Option<NaiveDate>,
) -> Res<()> {
    write(&app, &db, |s| {
        if let Some(date) = date {
            let uids: Vec<String> = orders.iter().map(|(uid, _)| uid.clone()).collect();
            s.schedule(&uids, Some(When::On { date }), today())?;
        }
        s.reorder(&orders, in_today, evening, set_heading.then_some(heading))
    })
}

#[tauri::command]
pub fn trash(app: AppHandle, db: State<Db>, uids: Vec<String>) -> Res<()> {
    write(&app, &db, |s| s.trash(&uids))
}

#[tauri::command]
pub fn restore(app: AppHandle, db: State<Db>, uids: Vec<String>) -> Res<()> {
    write(&app, &db, |s| s.restore(&uids))
}

#[tauri::command]
pub fn empty_trash(app: AppHandle, db: State<Db>) -> Res<()> {
    write(&app, &db, |s| s.empty_trash())
}

#[tauri::command]
pub fn duplicate(app: AppHandle, db: State<Db>, uids: Vec<String>) -> Res<Vec<String>> {
    write(&app, &db, |s| s.duplicate(&uids))
}

#[tauri::command]
pub fn delete_if_blank(app: AppHandle, db: State<Db>, uid: String) -> Res<bool> {
    edit(&app, &db, |s| s.delete_if_blank(&uid))
}

#[tauri::command]
pub fn add_item(app: AppHandle, db: State<Db>, task: String, after: Option<String>, title: String) -> Res<String> {
    write(&app, &db, |s| s.add_checklist_item(&task, after.as_deref(), &title))
}

#[tauri::command]
pub fn item_title(app: AppHandle, db: State<Db>, uid: String, title: String) -> Res<()> {
    edit(&app, &db, |s| s.set_checklist_title(&uid, &title))
}

#[tauri::command]
pub fn item_done(app: AppHandle, db: State<Db>, uid: String, done: bool) -> Res<()> {
    write(&app, &db, |s| s.set_checklist_done(&uid, done))
}

#[tauri::command]
pub fn move_item(app: AppHandle, db: State<Db>, uid: String, order: f64) -> Res<()> {
    write(&app, &db, |s| s.move_checklist_item(&uid, order))
}

#[tauri::command]
pub fn delete_item(app: AppHandle, db: State<Db>, uid: String) -> Res<()> {
    write(&app, &db, |s| s.delete_checklist_item(&uid))
}

#[tauri::command]
pub fn set_tags(app: AppHandle, db: State<Db>, uid: String, tags: Vec<String>) -> Res<()> {
    write(&app, &db, |s| s.set_tags(&uid, &tags))
}

#[tauri::command]
pub fn rename_tag(app: AppHandle, db: State<Db>, from: String, to: String) -> Res<()> {
    write(&app, &db, |s| s.rename_tag(&from, &to))
}

#[tauri::command]
pub fn delete_tag(app: AppHandle, db: State<Db>, title: String) -> Res<()> {
    write(&app, &db, |s| s.delete_tag(&title))
}

#[tauri::command]
pub fn add_heading(app: AppHandle, db: State<Db>, project: String, title: String, after: Option<String>) -> Res<String> {
    write(&app, &db, |s| s.add_heading(&project, &title, after.as_deref()))
}

#[tauri::command]
pub fn rename_heading(app: AppHandle, db: State<Db>, uid: String, title: String) -> Res<()> {
    edit(&app, &db, |s| s.rename_heading(&uid, &title))
}

#[tauri::command]
pub fn delete_heading(app: AppHandle, db: State<Db>, uid: String) -> Res<()> {
    write(&app, &db, |s| s.delete_heading(&uid))
}

#[tauri::command]
pub fn task_to_project(app: AppHandle, db: State<Db>, uid: String) -> Res<Option<String>> {
    write(&app, &db, |s| s.task_to_project(&uid))
}

#[tauri::command]
pub fn heading_to_project(app: AppHandle, db: State<Db>, uid: String) -> Res<Option<String>> {
    write(&app, &db, |s| s.heading_to_project(&uid))
}

#[tauri::command]
pub fn add_project(app: AppHandle, db: State<Db>, area: Option<String>, title: String) -> Res<String> {
    write(&app, &db, |s| s.add_project(area.as_deref(), &title))
}

#[tauri::command]
pub fn project_title(app: AppHandle, db: State<Db>, uid: String, title: String) -> Res<()> {
    edit(&app, &db, |s| s.set_project_title(&uid, &title))
}

#[tauri::command]
pub fn project_notes(app: AppHandle, db: State<Db>, uid: String, notes: String) -> Res<()> {
    edit(&app, &db, |s| s.set_project_notes(&uid, &notes))
}

#[tauri::command]
pub fn schedule_project(app: AppHandle, db: State<Db>, uid: String, when: Option<When>) -> Res<()> {
    write(&app, &db, |s| s.schedule_project(&uid, when, today()))
}

#[tauri::command]
pub fn project_deadline(app: AppHandle, db: State<Db>, uid: String, deadline: Option<NaiveDate>) -> Res<()> {
    write(&app, &db, |s| s.set_project_deadline(&uid, deadline))
}

#[tauri::command]
pub fn complete_project(app: AppHandle, db: State<Db>, uid: String, status: Status) -> Res<()> {
    write(&app, &db, |s| s.complete_project(&uid, status))
}

#[tauri::command]
pub fn trash_project(app: AppHandle, db: State<Db>, uid: String) -> Res<()> {
    write(&app, &db, |s| s.trash_project(&uid))
}

#[tauri::command]
pub fn restore_project(app: AppHandle, db: State<Db>, uid: String) -> Res<()> {
    write(&app, &db, |s| s.restore_project(&uid))
}

#[tauri::command]
pub fn move_project(app: AppHandle, db: State<Db>, uid: String, area: Option<String>, order: Option<f64>) -> Res<()> {
    write(&app, &db, |s| s.move_project(&uid, area.as_deref(), order))
}

#[tauri::command]
pub fn add_issue(app: AppHandle, db: State<Db>, issue: rydd_core::issues::Issue, destination: Destination) -> Res<String> {
    write(&app, &db, |s| s.add_issue(&issue, destination, today()))
}

#[tauri::command]
pub fn set_area_local(app: AppHandle, db: State<Db>, uid: String, local: bool) -> Res<()> {
    write(&app, &db, |s| s.set_area_local(&uid, local))
}

#[tauri::command]
pub fn set_project_local(app: AppHandle, db: State<Db>, uid: String, local: bool) -> Res<()> {
    write(&app, &db, |s| s.set_project_local(&uid, local))
}

#[tauri::command]
pub fn add_area(app: AppHandle, db: State<Db>, title: String) -> Res<String> {
    write(&app, &db, |s| s.add_area(&title))
}

#[tauri::command]
pub fn rename_area(app: AppHandle, db: State<Db>, uid: String, title: String) -> Res<()> {
    edit(&app, &db, |s| s.rename_area(&uid, &title))
}

#[tauri::command]
pub fn delete_area(app: AppHandle, db: State<Db>, uid: String) -> Res<()> {
    write(&app, &db, |s| s.delete_area(&uid))
}

#[tauri::command]
pub fn move_area(app: AppHandle, db: State<Db>, uid: String, order: f64) -> Res<()> {
    write(&app, &db, |s| s.move_area(&uid, order))
}

#[tauri::command]
pub fn parse_dates(parser: State<DateParser>, text: String) -> Vec<Suggestion> {
    parser.suggest(&text, today())
}

#[tauri::command]
pub fn setting(db: State<Db>, key: String) -> Res<Option<String>> {
    db.0.lock().unwrap().setting(&key).map_err(err)
}

#[tauri::command]
pub fn set_setting(db: State<Db>, key: String, value: String) -> Res<()> {
    db.0.lock().unwrap().set_setting(&key, &value).map_err(err)
}
