use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

static WAS_ACTIVE: AtomicBool = AtomicBool::new(false);
static BEFORE: AtomicI32 = AtomicI32::new(0);
// a fade-out that's still going, and which showing it belongs to
static CLOSING: AtomicBool = AtomicBool::new(false);
static SHOWN: AtomicU32 = AtomicU32::new(0);

// room for the panel's shadow, same as in quick.scss
#[cfg(target_os = "macos")]
const EDGE: f64 = 0.0;
#[cfg(not(target_os = "macos"))]
const EDGE: f64 = 16.0;

fn window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(w) = app.get_webview_window("quick") {
        return Ok(w);
    }
    let builder = WebviewWindowBuilder::new(app, "quick", WebviewUrl::App("quick.html".into()))
        .title("Quick Entry")
        .inner_size(560.0 + 2.0 * EDGE, 132.0 + 2.0 * EDGE)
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
    // the page draws the panel and its shadow, so the panel can fade
    #[cfg(not(target_os = "macos"))]
    let builder = builder.transparent(true).shadow(false);
    let w = builder.build()?;
    // or the first showing flashes fully in before the fade
    #[cfg(target_os = "macos")]
    with_ns_window(&w, |n| {
        n.setAlphaValue(0.0);
        round_corners(n);
    })?;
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
    if w.is_visible()? && !CLOSING.load(Ordering::SeqCst) {
        return close(app, true);
    }
    CLOSING.store(false, Ordering::SeqCst);
    SHOWN.fetch_add(1, Ordering::SeqCst);
    let active = app.webview_windows().values().any(|w| w.is_focused().unwrap_or(false));
    WAS_ACTIVE.store(active, Ordering::SeqCst);
    #[cfg(target_os = "macos")]
    if !active {
        let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication();
        BEFORE.store(front.map_or(0, |a| a.processIdentifier()), Ordering::SeqCst);
    }
    w.center()?;
    // macOS's own animation on the way in sometimes shows it fully first, so only ours
    #[cfg(target_os = "macos")]
    with_ns_window(&w, |n| {
        n.setAnimationBehavior(objc2_app_kit::NSWindowAnimationBehavior::None);
        n.setAlphaValue(0.0);
    })?;
    w.show()?;
    #[cfg(target_os = "macos")]
    fade_in(w.clone());
    w.set_focus()?;
    w.emit("quick-shown", ())?;
    Ok(())
}

pub fn close(app: &AppHandle, hand_back: bool) -> tauri::Result<()> {
    let Some(w) = app.get_webview_window("quick") else { return Ok(()) };
    if !w.is_visible()? {
        return Ok(());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = hand_back;
        fade_out(w)
    }
    #[cfg(target_os = "macos")]
    {
        w.hide()?;
        // not app.hide(), that hides the main window too
        if hand_back && !WAS_ACTIVE.load(Ordering::SeqCst) {
            let pid = BEFORE.swap(0, Ordering::SeqCst);
            let handle = app.clone();
            app.run_on_main_thread(move || {
                if !activate(pid) {
                    let _ = handle.hide();
                }
            })?;
        }
        Ok(())
    }
}

// the page fades the panel out first, a bit quicker than this
#[cfg(not(target_os = "macos"))]
fn fade_out(w: WebviewWindow) -> tauri::Result<()> {
    if CLOSING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let shown = SHOWN.load(Ordering::SeqCst);
    w.emit("quick-hide", ())?;
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        // shown again in the meantime
        if SHOWN.load(Ordering::SeqCst) == shown && CLOSING.swap(false, Ordering::SeqCst) {
            let _ = w.hide();
        }
    });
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

// stepped by hand, the animator sometimes lets the window show fully for a frame first
#[cfg(target_os = "macos")]
fn fade_in(w: WebviewWindow) {
    use objc2_app_kit::NSWindowAnimationBehavior;
    const STEPS: u32 = 8;
    let shown = SHOWN.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        for step in 1..=STEPS {
            std::thread::sleep(std::time::Duration::from_millis(15));
            if SHOWN.load(Ordering::SeqCst) != shown {
                return;
            }
            let t = f64::from(step) / f64::from(STEPS);
            let _ = with_ns_window(&w, move |n| {
                n.setAlphaValue(1.0 - (1.0 - t) * (1.0 - t));
                // its fade on the way out is fine
                if step == STEPS {
                    n.setAnimationBehavior(NSWindowAnimationBehavior::UtilityWindow);
                }
            });
        }
    });
}

// the glass alone leaves square corners on macOS 27, so clip the whole window, same radius as quick.scss
#[cfg(target_os = "macos")]
fn round_corners(window: &objc2_app_kit::NSWindow) {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    let Some(content) = window.contentView() else { return };
    content.setWantsLayer(true);
    let layer: Option<Retained<AnyObject>> = unsafe { msg_send![&*content, layer] };
    if let Some(layer) = layer {
        let _: () = unsafe { msg_send![&*layer, setCornerRadius: 12.0_f64] };
        let _: () = unsafe { msg_send![&*layer, setMasksToBounds: true] };
    }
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
