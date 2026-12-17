pub fn supported() -> bool {
    #[cfg(target_os = "macos")]
    return objc2::available!(macos = 26.0);
    #[cfg(not(target_os = "macos"))]
    false
}

#[tauri::command]
pub fn sidebar_glass(window: tauri::WebviewWindow, width: f64) -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        if !supported() {
            return None;
        }
        // 27 put sidebars back against the edges
        let floating = !objc2::available!(macos = 27.0);
        let ns_window = window.ns_window().ok()? as usize;
        window
            .run_on_main_thread(move || unsafe { mac::place(&*(ns_window as *const _), width, floating) })
            .ok()?;
        Some(if floating { "floating" } else { "flush" })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, width);
        None
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAutoresizingMaskOptions, NSGlassEffectView, NSWindow, NSWindowOrderingMode};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use std::cell::RefCell;

    // same as in sidebar.css
    const INSET: f64 = 8.0;
    const RADIUS: f64 = 18.0;

    thread_local! {
        static GLASS: RefCell<Option<Retained<NSGlassEffectView>>> = const { RefCell::new(None) };
    }

    pub unsafe fn place(window: &NSWindow, width: f64, floating: bool) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(content) = window.contentView() else { return };
        let height = content.frame().size.height;
        let inset = if floating { INSET } else { 0.0 };
        let frame = NSRect::new(NSPoint::new(inset, inset), NSSize::new(width - inset, height - 2.0 * inset));
        GLASS.with_borrow_mut(|glass| {
            let hidden = width <= 0.0;
            if let Some(glass) = glass {
                glass.setHidden(hidden);
                if !hidden {
                    glass.setFrame(frame);
                }
                return;
            }
            if hidden {
                return;
            }
            let view = NSGlassEffectView::initWithFrame(mtm.alloc(), frame);
            if floating {
                view.setCornerRadius(RADIUS);
            }
            view.setAutoresizingMask(
                NSAutoresizingMaskOptions::ViewHeightSizable | NSAutoresizingMaskOptions::ViewMaxXMargin,
            );
            // over the sidebar material, glass can't blur what's behind the window
            let webview = content.subviews().lastObject();
            content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, webview.as_deref());
            *glass = Some(view);
        });
    }
}
