#[tauri::command]
pub fn accent_color() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSColor, NSColorSpace};
        let color = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
        let (r, g, b) = (color.redComponent(), color.greenComponent(), color.blueComponent());
        let c = |v: f64| (v * 255.0).round() as u8;
        Some(format!("{}, {}, {}", c(r), c(g), c(b)))
    }
    #[cfg(not(target_os = "macos"))]
    None
}
