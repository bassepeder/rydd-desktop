use crate::commands::Db;
use chrono::{Local, NaiveTime};
use std::collections::HashSet;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

// one missed while Rydd was closed isn't worth a notification hours later
const LATE_MINUTES: i64 = 15;

pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut shown = HashSet::new();
        let mut asked = false;
        loop {
            if !asked && any_ahead(&app) {
                ask();
                asked = true;
            }
            for (title, list) in due(&app, &mut shown) {
                let mut note = app.notification().builder().title(title);
                if let Some(list) = list {
                    note = note.body(list);
                }
                let _ = note.show();
            }
            std::thread::sleep(Duration::from_secs(20));
        }
    });
}

fn any_ahead(app: &AppHandle) -> bool {
    let Some(db) = app.try_state::<Db>() else { return false };
    let today = Local::now().date_naive();
    db.0.lock().unwrap().any_reminders_from(today).unwrap_or(false)
}

// macOS asks on the first notification and drops that one, so ask before one is due
#[cfg(target_os = "macos")]
fn ask() {
    use objc2_user_notifications::{UNAuthorizationOptions, UNUserNotificationCenter};
    // a bare binary from `tauri dev` has no bundle, and the call would crash it
    if !std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/")) {
        return;
    }
    let done = block2::RcBlock::new(|_: objc2::runtime::Bool, _: *mut objc2_foundation::NSError| {});
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &done);
}

#[cfg(not(target_os = "macos"))]
fn ask() {}

fn due(app: &AppHandle, shown: &mut HashSet<String>) -> Vec<(String, Option<String>)> {
    let Some(db) = app.try_state::<Db>() else { return vec![] };
    let store = db.0.lock().unwrap();
    let now = Local::now().naive_local();
    let Ok(tasks) = store.reminders_on(now.date()) else { return vec![] };
    let mut out = vec![];
    for t in tasks {
        let Some(at) = t.reminder.as_deref().and_then(|r| NaiveTime::parse_from_str(r, "%H:%M").ok()) else { continue };
        let when = now.date().and_time(at);
        if when > now || (now - when).num_minutes() >= LATE_MINUTES || !shown.insert(format!("{} {when}", t.uid)) {
            continue;
        }
        let list = match (&t.project, &t.area) {
            (Some(p), _) => store.project(p).ok().flatten().map(|p| p.title),
            (None, Some(a)) => store.areas().ok().and_then(|all| all.into_iter().find(|x| &x.uid == a)).map(|a| a.title),
            _ => None,
        };
        out.push((t.title, list.filter(|l| !l.is_empty())));
    }
    out
}
