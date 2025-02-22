use tauri::plugin::Builder as PluginBuilder;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let locale = sys_locale::get_locale().unwrap_or_else(|| "en".into());
    tauri::Builder::default()
        .plugin(
            PluginBuilder::<tauri::Wry>::new("locale")
                .js_init_script(format!("window.__RYDD_LOCALE__ = {};", serde_json::to_string(&locale).unwrap()))
                .build(),
        )
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

