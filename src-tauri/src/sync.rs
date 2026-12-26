use crate::commands::Db;
use crate::seal::{self, Closed, Code};
use rydd_core::store::now_millis;
use rydd_core::sync::{SyncContent, SyncFile, merge};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};

const DAY: i64 = 86_400_000;
// below KEEP_DELETED, or a device that was offline for ages brings deleted to-dos back
const STALE: i64 = 300 * DAY;
const KEEP_DELETED: i64 = 365 * DAY;
const REFRESH: i64 = 7 * DAY;

static WAKE: OnceLock<Mutex<Sender<()>>> = OnceLock::new();

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    folder: Option<String>,
    last: Option<i64>,
    error: Option<String>,
    code: Option<String>,
}

fn device_id(app: &AppHandle) -> Result<String, String> {
    // not in the database, so a copied database doesn't take over another computer's file
    let path = app.path().app_data_dir().map_err(|e| e.to_string())?.join("sync-device");
    if !path.exists() {
        std::fs::write(&path, rydd_core::model::new_uid()).map_err(|e| e.to_string())?;
    }
    Ok(std::fs::read_to_string(path).map_err(|e| e.to_string())?.trim().to_string())
}

fn setting(app: &AppHandle, key: &str) -> Option<String> {
    app.state::<Db>().0.lock().unwrap().setting(key).ok().flatten()
}

fn set(app: &AppHandle, key: &str, value: &str) {
    let _ = app.state::<Db>().0.lock().unwrap().set_setting(key, value);
}

fn code(app: &AppHandle) -> Option<Code> {
    Code::parse(&setting(app, "syncCode")?)
}

#[derive(Default)]
struct Others {
    read: Vec<SyncContent>,
    other_code: Vec<String>,
    unreadable: Vec<String>,
}

impl Others {
    // not a single file opens, so it's this code that's wrong
    fn locked(&self) -> bool {
        self.read.is_empty() && !self.other_code.is_empty()
    }
}

fn others(folder: &Path, mine: &str, device: &str, now: i64, code: Option<Code>) -> Result<Others, String> {
    let mut out = Others::default();
    for entry in std::fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name == mine || !name.starts_with("rydd-") || !name.ends_with(".json") {
            continue;
        }
        match seal::open(&std::fs::read_to_string(entry.path()).unwrap_or_default(), code) {
            Ok(file) if file.device != device && file.written_at > now - STALE => out.read.push(file.content),
            Ok(_) => {}
            Err(Closed::OtherCode) => out.other_code.push(name),
            Err(Closed::Unreadable) => out.unreadable.push(name),
        }
    }
    Ok(out)
}

pub fn run(app: &AppHandle) -> Result<(), String> {
    let Some(folder) = setting(app, "syncFolder").map(PathBuf::from) else { return Ok(()) };
    let result = run_in(app, &folder);
    match &result {
        Ok(problem) => set(app, "syncError", problem.as_deref().unwrap_or_default()),
        Err(e) => set(app, "syncError", e),
    }
    let _ = app.emit("sync-status", ());
    result.map(|_| ())
}

fn run_in(app: &AppHandle, folder: &Path) -> Result<Option<String>, String> {
    if !folder.is_dir() {
        return Err("folder".into());
    }
    let device = device_id(app)?;
    let mine = format!("rydd-{device}.json");
    let now = now_millis();
    let others = others(folder, &mine, &device, now, code(app))?;
    let code = match code(app) {
        Some(code) => code,
        None if others.locked() => return Ok(others.other_code.first().map(|name| format!("code:{name}"))),
        None => {
            let code = Code::random()?;
            set(app, "syncCode", &code.to_string());
            code
        }
    };
    let (content, changed) = {
        let db = app.state::<Db>();
        let mut store = db.0.lock().unwrap();
        store
            .transaction(|s| {
                s.forget_deleted_before(now - KEEP_DELETED)?;
                let m = merge(&s.sync_content()?, &others.read);
                if !m.is_empty() {
                    s.apply(&m)?;
                }
                let content = s.export_content()?;
                s.mark_synced(&content)?;
                Ok((content, !m.is_empty()))
            })
            .map_err(|e| e.to_string())?
    };
    if changed {
        let _ = app.emit("changed", ());
    }
    let mut hasher = DefaultHasher::new();
    serde_json::to_string(&content).unwrap_or_default().hash(&mut hasher);
    let hash = hasher.finish().to_string();
    let last: i64 = setting(app, "syncLastWritten").and_then(|v| v.parse().ok()).unwrap_or(0);
    // at least once a week, so the other devices don't treat this one as stale
    if setting(app, "syncLastHash").as_deref() != Some(hash.as_str()) || now - last > REFRESH || !folder.join(&mine).exists() {
        let text = code.seal(&SyncFile { format: 1, device, written_at: now, content })?;
        // Syncthing and friends can pick up a half written file, so write next to it and rename
        let tmp = folder.join(format!(".{mine}.tmp"));
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, folder.join(&mine)).map_err(|e| e.to_string())?;
        set(app, "syncLastHash", &hash);
        set(app, "syncLastWritten", &now.to_string());
    }
    set(app, "syncLast", &now.to_string());
    let other_code = others.other_code.first().map(|name| format!("code:{name}"));
    Ok(other_code.or_else(|| others.unreadable.first().map(|name| format!("file:{name}"))))
}

pub fn soon(_app: &AppHandle) {
    if let Some(tx) = WAKE.get() {
        let _ = tx.lock().unwrap().send(());
    }
}

pub fn start(app: &AppHandle) {
    let (tx, rx) = channel::<()>();
    let _ = WAKE.set(Mutex::new(tx));
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = run(&app);
        loop {
            match rx.recv_timeout(Duration::from_secs(300)) {
                Ok(()) => while rx.recv_timeout(Duration::from_secs(3)).is_ok() {},
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let _ = run(&app);
        }
    });
}

#[tauri::command]
pub fn sync_status(app: AppHandle) -> Status {
    Status {
        folder: setting(&app, "syncFolder"),
        last: setting(&app, "syncLast").and_then(|v| v.parse().ok()),
        error: setting(&app, "syncError").filter(|e| !e.is_empty()),
        code: code(&app).map(|c| c.to_string()),
    }
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> Result<(), String> {
    run(&app)
}

#[tauri::command]
pub fn stop_sync(app: AppHandle) {
    let db = app.state::<Db>();
    let store = db.0.lock().unwrap();
    for key in ["syncFolder", "syncCode", "syncLastHash", "syncLastWritten", "syncLast", "syncError"] {
        let _ = store.set_setting(key, "");
    }
    drop(store);
    let _ = app.emit("sync-status", ());
}

#[derive(Deserialize)]
pub struct Question {
    title: String,
    prompt: String,
    add: String,
    replace: String,
    cancel: String,
}

// gives the folder back if it needs a code first
#[tauri::command]
pub async fn choose_sync_folder(app: AppHandle, window: tauri::WebviewWindow, question: Question) -> Result<Option<PathBuf>, String> {
    // not as a sheet, the dialog plugin raises the panel's level and the window keeps floating after
    let picker = app.dialog().file().set_can_create_directories(true);
    let Some(picked) = picker.blocking_pick_folder() else { return Ok(None) };
    let folder = picked.into_path().map_err(|e| e.to_string())?;
    let opened = join(&app, &window, &folder, code(&app), question)?;
    Ok((!opened).then_some(folder))
}

#[tauri::command]
pub async fn enter_sync_code(
    app: AppHandle,
    window: tauri::WebviewWindow,
    folder: PathBuf,
    code: String,
    question: Question,
) -> Result<bool, String> {
    let Some(code) = Code::parse(&code) else { return Ok(false) };
    join(&app, &window, &folder, Some(code), question)
}

fn join(app: &AppHandle, window: &tauri::WebviewWindow, folder: &Path, code: Option<Code>, question: Question) -> Result<bool, String> {
    let device = device_id(app)?;
    let theirs = others(folder, &format!("rydd-{device}.json"), &device, now_millis(), code)?;
    if theirs.locked() {
        return Ok(false);
    }
    let has_own = {
        let db = app.state::<Db>();
        let store = db.0.lock().unwrap();
        let c = store.sync_content().map_err(|e| e.to_string())?;
        !c.tasks.is_empty() || !c.projects.is_empty() || !c.areas.is_empty()
    };
    let already_there = setting(app, "syncFolder").is_some_and(|f| Path::new(&f) == folder);
    if has_own && !theirs.read.is_empty() && !already_there {
        let Question { title, prompt, add, replace, cancel } = question;
        let answer = app
            .dialog()
            .message(prompt)
            .title(title)
            .parent(window)
            .buttons(MessageDialogButtons::YesNoCancelCustom(add.clone(), replace.clone(), cancel))
            .blocking_show_with_result();
        let replacing = match answer {
            MessageDialogResult::Yes | MessageDialogResult::Ok => false,
            MessageDialogResult::No => true,
            MessageDialogResult::Custom(label) if label == add => false,
            MessageDialogResult::Custom(label) if label == replace => true,
            _ => return Ok(true),
        };
        if replacing {
            let db = app.state::<Db>();
            let mut store = db.0.lock().unwrap();
            store.clear_for_sync().map_err(|e| e.to_string())?;
        }
    }
    set(app, "syncFolder", &folder.to_string_lossy());
    set(app, "syncCode", &code.map_or(String::new(), |c| c.to_string()));
    set(app, "syncLastHash", "");
    let _ = app.emit("changed", ());
    run(app)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_can_and_names_the_rest() {
        let dir = std::env::temp_dir().join(format!("rydd-sync-{}", rydd_core::model::new_uid()));
        std::fs::create_dir(&dir).unwrap();
        let (code, other) = (Code::random().unwrap(), Code::random().unwrap());
        let file = SyncFile { format: 1, device: "laptop".into(), written_at: 100, content: SyncContent::default() };
        let sealed = code.seal(&file).unwrap();
        for (name, text) in [
            ("rydd-good.json", sealed.clone()),
            ("rydd-good 2.json", sealed.clone()),
            ("rydd-half.json", sealed[..40].to_string()),
            ("rydd-open.json", serde_json::to_string(&file).unwrap()),
            ("rydd-other.json", other.seal(&file).unwrap()),
            ("rydd-mine.json", "mine, so not read".into()),
            ("notes.json", "not from Rydd".into()),
            (".rydd-good.json.tmp", "being written".into()),
        ] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let look = |code| {
            let mut o = others(&dir, "rydd-mine.json", "me", 200, code).unwrap();
            o.unreadable.sort();
            o
        };
        let found = look(Some(code));
        assert_eq!(found.read.len(), 2);
        assert_eq!(found.other_code, ["rydd-other.json"]);
        assert_eq!(found.unreadable, ["rydd-half.json", "rydd-open.json"]);
        assert!(!found.locked());
        assert!(look(None).locked());
        assert!(look(Some(Code::random().unwrap())).locked());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
