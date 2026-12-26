#[tauri::command]
pub fn accent_color() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        rgb(&objc2_app_kit::NSColor::controlAccentColor())
    }
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(target_os = "macos")]
pub fn rgb(color: &objc2_app_kit::NSColor) -> Option<String> {
    use objc2_app_kit::NSColorSpace;
    let color = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let (r, g, b) = (color.redComponent(), color.greenComponent(), color.blueComponent());
    let c = |v: f64| (v * 255.0).round() as u8;
    Some(format!("{}, {}, {}", c(r), c(g), c(b)))
}
