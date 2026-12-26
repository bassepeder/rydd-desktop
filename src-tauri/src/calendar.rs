use crate::commands::Db;
use chrono::NaiveDate;
use rydd_core::calendar::{self, Day};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    id: String,
    title: String,
    account: String,
    color: Option<String>,
    shown: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSettings {
    on: bool,
    access: &'static str,
    calendars: Vec<Calendar>,
}

fn on(db: &State<Db>) -> bool {
    db.0.lock().unwrap().setting("calendar").ok().flatten().as_deref() == Some("on")
}

fn hidden(db: &State<Db>) -> Vec<String> {
    let value = db.0.lock().unwrap().setting("calendarsHidden").ok().flatten();
    value.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

#[tauri::command]
pub fn calendar_settings(db: State<Db>) -> CalendarSettings {
    let hidden = hidden(&db);
    let access = mac::access();
    let calendars = if access == "granted" { mac::calendars() } else { vec![] };
    CalendarSettings {
        on: on(&db),
        access,
        calendars: calendars
            .into_iter()
            .map(|(id, title, account, color)| Calendar { shown: !hidden.contains(&id), id, title, account, color })
            .collect(),
    }
}

#[tauri::command]
pub fn set_calendar(app: AppHandle, db: State<Db>, on: bool) -> Result<(), String> {
    db.0.lock().unwrap().set_setting("calendar", if on { "on" } else { "off" }).map_err(|e| e.to_string())?;
    if on && mac::access() == "unknown" {
        mac::ask(app.clone());
    }
    let _ = app.emit("calendar", ());
    Ok(())
}

#[tauri::command]
pub fn show_calendar(app: AppHandle, db: State<Db>, id: String, shown: bool) -> Result<(), String> {
    let mut hidden = hidden(&db);
    hidden.retain(|h| *h != id);
    if !shown {
        hidden.push(id);
    }
    let value = serde_json::to_string(&hidden).map_err(|e| e.to_string())?;
    db.0.lock().unwrap().set_setting("calendarsHidden", &value).map_err(|e| e.to_string())?;
    let _ = app.emit("calendar", ());
    Ok(())
}

#[tauri::command]
pub fn calendar_events(db: State<Db>, from: NaiveDate, days: u32) -> Vec<Day> {
    if !on(&db) || mac::access() != "granted" {
        return vec![];
    }
    calendar::by_day(&mac::events(from, days, &hidden(&db)), from, days)
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use chrono::{DateTime, Days, Local, NaiveDate, NaiveDateTime, NaiveTime};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, NSObjectProtocol};
    use objc2::sel;
    use objc2_event_kit::{EKAuthorizationStatus, EKCalendar, EKEntityType, EKEventStore};
    use objc2_foundation::{NSArray, NSDate, NSError};
    use rydd_core::calendar::Event;
    use std::cell::RefCell;
    use tauri::{AppHandle, Emitter};

    thread_local! {
        static STORE: RefCell<Option<Retained<EKEventStore>>> = const { RefCell::new(None) };
    }

    // made once access is there, since one made before has no calendars in it
    fn with_store<T>(f: impl FnOnce(&EKEventStore) -> T) -> T {
        STORE.with(|s| f(s.borrow_mut().get_or_insert_with(|| unsafe { EKEventStore::new() })))
    }

    pub fn access() -> &'static str {
        match unsafe { EKEventStore::authorizationStatusForEntityType(EKEntityType::Event) } {
            EKAuthorizationStatus::FullAccess => "granted",
            EKAuthorizationStatus::NotDetermined => "unknown",
            _ => "denied",
        }
    }

    #[allow(deprecated)]
    pub fn ask(app: AppHandle) {
        // a bare binary from `tauri dev` has no usage text, and asking would crash it
        if !std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/")) {
            return;
        }
        let store = unsafe { EKEventStore::new() };
        let kept = store.clone();
        let done = RcBlock::new(move |_: Bool, _: *mut NSError| {
            let _ = &kept;
            let _ = app.emit("calendar", ());
        });
        unsafe {
            if store.respondsToSelector(sel!(requestFullAccessToEventsWithCompletion:)) {
                store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&done));
            } else {
                store.requestAccessToEntityType_completion(EKEntityType::Event, RcBlock::as_ptr(&done));
            }
        }
    }

    fn all(store: &EKEventStore) -> Vec<Retained<EKCalendar>> {
        unsafe { store.calendarsForEntityType(EKEntityType::Event) }.to_vec()
    }

    fn color(c: &EKCalendar) -> Option<String> {
        let color = unsafe { c.color() };
        crate::accent::rgb(&color)
    }

    pub fn calendars() -> Vec<(String, String, String, Option<String>)> {
        let mut out: Vec<_> = with_store(|s| {
            all(s)
                .iter()
                .map(|c| unsafe {
                    let account = c.source().map(|s| s.title().to_string()).unwrap_or_default();
                    (c.calendarIdentifier().to_string(), c.title().to_string(), account, color(c))
                })
                .collect()
        });
        out.sort_by(|a, b| (&a.2, &a.1).cmp(&(&b.2, &b.1)));
        out
    }

    fn date(day: NaiveDate) -> Option<Retained<NSDate>> {
        let at = day.and_time(NaiveTime::MIN).and_local_timezone(Local).earliest()?;
        Some(NSDate::dateWithTimeIntervalSince1970(at.timestamp() as f64))
    }

    fn local(d: &NSDate) -> Option<NaiveDateTime> {
        let ms = (d.timeIntervalSince1970() * 1000.0).round() as i64;
        Some(DateTime::from_timestamp_millis(ms)?.with_timezone(&Local).naive_local())
    }

    pub fn events(from: NaiveDate, days: u32, hidden: &[String]) -> Vec<Event> {
        let (Some(start), Some(end)) = (date(from), date(from + Days::new(days as u64))) else { return vec![] };
        with_store(|s| unsafe {
            let shown: Vec<_> = all(s).into_iter().filter(|c| !hidden.contains(&c.calendarIdentifier().to_string())).collect();
            if shown.is_empty() {
                return vec![];
            }
            let query = s.predicateForEventsWithStartDate_endDate_calendars(&start, &end, Some(&NSArray::from_retained_slice(&shown)));
            s.eventsMatchingPredicate(&query)
                .to_vec()
                .iter()
                .filter_map(|e| {
                    Some(Event {
                        title: e.title().to_string(),
                        start: local(&e.startDate())?,
                        end: local(&e.endDate())?,
                        all_day: e.isAllDay(),
                        color: e.calendar().and_then(|c| color(&c)),
                    })
                })
                .collect()
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    use chrono::NaiveDate;
    use rydd_core::calendar::Event;
    use tauri::AppHandle;

    pub fn access() -> &'static str {
        "denied"
    }

    pub fn ask(_: AppHandle) {}

    pub fn calendars() -> Vec<(String, String, String, Option<String>)> {
        vec![]
    }

    pub fn events(_: NaiveDate, _: u32, _: &[String]) -> Vec<Event> {
        vec![]
    }
}
