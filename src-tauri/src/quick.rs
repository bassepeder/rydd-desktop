use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static WAS_ACTIVE: AtomicBool = AtomicBool::new(false);

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window("quick") {
        return Ok(w);
    }
    let builder = WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("quick.html".into()))
        .title("Quick Entry")
        .inner_size(560.0, 132.0)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .center();
    #[cfg(target_os = "macos")]
    let builder = builder.transparent(true).effects(tauri::utils::config::WindowEffectsConfig {
        effects: vec![tauri::window::Effect::Popover],
        state: Some(tauri::window::EffectState::Active),
        radius: Some(12.0),
        color: None,
    });
    let w = builder.build()?;
    let handle = app.clone();
    w.on_window_event(move |e| {
        if let tauri::WindowEvent::Focused(false) = e {
            let _ = close(&handle, false);
        }
    });
    Ok(w)
}

pub fn toggle(app: &AppHandle) -> tauri::Result<()> {
    let w = window(app)?;
    if w.is_visible()? {
        return close(app, true);
    }
    let active = app.webview_windows().values().any(|w| w.is_focused().unwrap_or(false));
    WAS_ACTIVE.store(active, Ordering::SeqCst);
    w.center()?;
    w.show()?;
    w.set_focus()?;
    w.emit("quick-shown", ())?;
    Ok(())
}

pub fn close(app: &AppHandle, hand_back: bool) -> tauri::Result<()> {
    let Some(w) = app.get_webview_window("quick") else { return Ok(()) };
    if !w.is_visible()? {
        return Ok(());
    }
    w.hide()?;
    #[cfg(target_os = "macos")]
    if hand_back && !WAS_ACTIVE.load(Ordering::SeqCst) {
        app.hide()?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = hand_back;
    Ok(())
}

#[tauri::command]
pub fn close_quick(app: AppHandle) -> Result<(), String> {
    close(&app, true).map_err(|e| e.to_string())
}
