use crate::commands::Db;
use rydd_core::store::now_millis;
use rydd_core::sync::{merge, SyncContent, SyncFile};
use serde::Serialize;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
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

// the files it can't read come back by name
fn others(folder: &Path, mine: &str, device: &str, now: i64) -> Result<(Vec<SyncContent>, Vec<String>), String> {
    let (mut out, mut unreadable) = (vec![], vec![]);
    for entry in std::fs::read_dir(folder).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if name == mine || !name.starts_with("rydd-") || !name.ends_with(".json") {
            continue;
        }
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        let Some(file) = serde_json::from_str::<SyncFile>(&text).ok().filter(|f| f.format == 1) else {
            unreadable.push(name);
            continue;
        };
        if file.device != device && file.written_at > now - STALE {
            out.push(file.content);
        }
    }
    Ok((out, unreadable))
}

pub fn run(app: &AppHandle) -> Result<(), String> {
    let Some(folder) = setting(app, "syncFolder").map(PathBuf::from) else { return Ok(()) };
    let result = run_in(app, &folder);
    match &result {
        Ok(unreadable) => set(app, "syncError", &unreadable.first().map_or(String::new(), |name| format!("file:{name}"))),
        Err(e) => set(app, "syncError", e),
    }
    let _ = app.emit("sync-status", ());
    result.map(|_| ())
}

fn run_in(app: &AppHandle, folder: &Path) -> Result<Vec<String>, String> {
    if !folder.is_dir() {
        return Err("folder".into());
    }
    let device = device_id(app)?;
    let mine = format!("rydd-{device}.json");
    let now = now_millis();
    let (others, unreadable) = others(folder, &mine, &device, now)?;
    let (content, changed) = {
        let db = app.state::<Db>();
        let mut store = db.0.lock().unwrap();
        store
            .transaction(|s| {
                s.forget_deleted_before(now - KEEP_DELETED)?;
                let m = merge(&s.sync_content()?, &others);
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
        let file = SyncFile { format: 1, device, written_at: now, content };
        let text = serde_json::to_string(&file).map_err(|e| e.to_string())?;
        // Syncthing and friends can pick up a half written file, so write next to it and rename
        let tmp = folder.join(format!(".{mine}.tmp"));
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, folder.join(&mine)).map_err(|e| e.to_string())?;
        set(app, "syncLastHash", &hash);
        set(app, "syncLastWritten", &now.to_string());
    }
    set(app, "syncLast", &now.to_string());
    Ok(unreadable)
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
    for key in ["syncFolder", "syncLastHash", "syncLastWritten", "syncLast", "syncError"] {
        let _ = store.set_setting(key, "");
    }
    drop(store);
    let _ = app.emit("sync-status", ());
}

#[tauri::command]
pub async fn choose_sync_folder(
    app: AppHandle,
    window: tauri::WebviewWindow,
    title: String,
    prompt: String,
    add: String,
    replace: String,
    cancel: String,
) -> Result<bool, String> {
    // not as a sheet, the dialog plugin raises the panel's level and the window keeps floating after
    let picker = app.dialog().file().set_can_create_directories(true);
    let Some(picked) = picker.blocking_pick_folder() else { return Ok(false) };
    let folder = picked.into_path().map_err(|e| e.to_string())?;
    let device = device_id(&app)?;
    let (theirs, _) = others(&folder, &format!("rydd-{device}.json"), &device, now_millis())?;
    let has_own = {
        let db = app.state::<Db>();
        let store = db.0.lock().unwrap();
        let c = store.sync_content().map_err(|e| e.to_string())?;
        !c.tasks.is_empty() || !c.projects.is_empty() || !c.areas.is_empty()
    };
    if has_own && !theirs.is_empty() {
        let answer = app
            .dialog()
            .message(prompt)
            .title(title)
            .parent(&window)
            .buttons(MessageDialogButtons::YesNoCancelCustom(add.clone(), replace.clone(), cancel))
            .blocking_show_with_result();
        let replacing = match answer {
            MessageDialogResult::Yes | MessageDialogResult::Ok => false,
            MessageDialogResult::No => true,
            MessageDialogResult::Custom(label) if label == add => false,
            MessageDialogResult::Custom(label) if label == replace => true,
            _ => return Ok(false),
        };
        if replacing {
            let db = app.state::<Db>();
            let mut store = db.0.lock().unwrap();
            store.clear_for_sync().map_err(|e| e.to_string())?;
        }
    }
    set(&app, "syncFolder", &folder.to_string_lossy());
    set(&app, "syncLastHash", "");
    let _ = app.emit("changed", ());
    run(&app)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_can_and_names_the_rest() {
        let dir = std::env::temp_dir().join(format!("rydd-sync-{}", rydd_core::model::new_uid()));
        std::fs::create_dir(&dir).unwrap();
        let file = |format| serde_json::to_string(&SyncFile { format, device: "phone".into(), written_at: 100, content: SyncContent::default() }).unwrap();
        for (name, text) in [
            ("rydd-good.json", file(1)),
            ("rydd-half.json", file(1)[..40].to_string()),
            ("rydd-newer.json", file(2)),
            ("rydd-mine.json", "mine, so not read".into()),
            ("notes.json", "not from Rydd".into()),
            (".rydd-good.json.tmp", "being written".into()),
        ] {
            std::fs::write(dir.join(name), text).unwrap();
        }
        let (read, mut unreadable) = others(&dir, "rydd-mine.json", "me", 200).unwrap();
        unreadable.sort();
        assert_eq!(read.len(), 1);
        assert_eq!(unreadable, ["rydd-half.json", "rydd-newer.json"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
