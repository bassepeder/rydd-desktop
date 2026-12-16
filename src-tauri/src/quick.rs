use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static WAS_ACTIVE: AtomicBool = AtomicBool::new(false);
static BEFORE: AtomicI32 = AtomicI32::new(0);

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
        effects: vec![tauri::window::Effect::LiquidGlassRegular, tauri::window::Effect::Popover],
        state: Some(tauri::window::EffectState::Active),
        radius: Some(12.0),
        color: None,
        ..Default::default()
    });
    let w = builder.build()?;
    // this one only fades out, fade_in does the rest
    #[cfg(target_os = "macos")]
    with_ns_window(&w, |n| n.setAnimationBehavior(objc2_app_kit::NSWindowAnimationBehavior::UtilityWindow))?;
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
    #[cfg(target_os = "macos")]
    if !active {
        let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication();
        BEFORE.store(front.map_or(0, |a| a.processIdentifier()), Ordering::SeqCst);
    }
    w.center()?;
    #[cfg(target_os = "macos")]
    with_ns_window(&w, |n| n.setAlphaValue(0.0))?;
    w.show()?;
    #[cfg(target_os = "macos")]
    with_ns_window(&w, fade_in)?;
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
    // not app.hide(), that hides the main window too
    #[cfg(target_os = "macos")]
    if hand_back && !WAS_ACTIVE.load(Ordering::SeqCst) {
        let pid = BEFORE.swap(0, Ordering::SeqCst);
        let handle = app.clone();
        app.run_on_main_thread(move || {
            if !activate(pid) {
                let _ = handle.hide();
            }
        })?;
    }
    #[cfg(not(target_os = "macos"))]
    let _ = hand_back;
    Ok(())
}

#[tauri::command]
pub fn close_quick(app: AppHandle) -> Result<(), String> {
    close(&app, true).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn with_ns_window(w: &WebviewWindow, f: impl FnOnce(&objc2_app_kit::NSWindow) + Send + 'static) -> tauri::Result<()> {
    let ns_window = w.ns_window()? as usize;
    w.run_on_main_thread(move || f(unsafe { &*(ns_window as *const _) }))
}

#[cfg(target_os = "macos")]
fn fade_in(window: &objc2_app_kit::NSWindow) {
    use objc2_app_kit::{NSAnimatablePropertyContainer, NSAnimationContext};
    NSAnimationContext::beginGrouping();
    NSAnimationContext::currentContext().setDuration(0.12);
    window.animator().setAlphaValue(1.0);
    NSAnimationContext::endGrouping();
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
fn activate(pid: i32) -> bool {
    use objc2_app_kit::{NSApplication, NSApplicationActivationOptions, NSRunningApplication};
    let Some(mtm) = objc2::MainThreadMarker::new() else { return false };
    let Some(other) = (pid > 0).then(|| NSRunningApplication::runningApplicationWithProcessIdentifier(pid)).flatten() else {
        return false;
    };
    // since macOS 14 the app in front has to give way first
    if objc2::available!(macos = 14.0) {
        NSApplication::sharedApplication(mtm).yieldActivationToApplication(&other);
        return other.activateFromApplication_options(
            &NSRunningApplication::currentApplication(),
            NSApplicationActivationOptions::empty(),
        );
    }
    other.activateWithOptions(NSApplicationActivationOptions::empty())
}
