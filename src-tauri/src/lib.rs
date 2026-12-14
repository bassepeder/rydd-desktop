mod accent;
mod commands;
mod glass;
mod issues;
mod menu;
mod quick;
mod settings;
mod sync;

use commands::*;
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tauri::plugin::Builder as PluginBuilder;
use tauri_plugin_window_state::StateFlags;

fn locale() -> String {
    sys_locale::get_locale().unwrap_or_else(|| "en".into())
}

pub(crate) fn norwegian() -> bool {
    let locale = locale();
    ["nb", "nn", "no"].iter().any(|l| locale.starts_with(l))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let locale = locale();
    let parser = rydd_core::dates::DateParser::new(&locale);
    let norwegian = norwegian();
    tauri::Builder::default()
        .manage(parser)
        .plugin(
            PluginBuilder::<tauri::Wry>::new("locale")
                .js_init_script(format!(
                    "window.__RYDD_LOCALE__ = {}; window.__RYDD_GLASS__ = {};",
                    serde_json::to_string(&locale).unwrap(),
                    glass::supported()
                ))
                .build(),
        )
        .menu(move |app| menu::build(app, norwegian))
        .on_menu_event(|app, event| {
            if event.id().0 == "settings" {
                let _ = settings::open(app);
            } else {
                let _ = app.emit("menu", event.id().0.as_str());
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcut("ctrl+space")
                .expect("valid shortcut")
                .with_handler(|app, _, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        let _ = quick::toggle(app);
                    }
                })
                .build(),
        )
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_denylist(&["quick"])
                .with_state_flags(StateFlags::all() & !StateFlags::VISIBLE)
                .build(),
        )
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let store = rydd_core::Store::open(&dir.join("rydd.db"))?;
            app.manage(Db(Mutex::new(store)));
            sync::start(app.handle());
            issues::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sidebar,
            list,
            detail,
            project,
            area,
            all_tags,
            search,
            open_settings,
            add_task,
            set_title,
            set_notes,
            schedule,
            set_deadline,
            set_status,
            move_tasks,
            reorder,
            trash,
            restore,
            empty_trash,
            duplicate,
            delete_if_blank,
            undo,
            redo,
            add_item,
            item_title,
            item_done,
            move_item,
            delete_item,
            set_tags,
            add_heading,
            rename_heading,
            delete_heading,
            add_project,
            project_title,
            project_notes,
            schedule_project,
            project_deadline,
            complete_project,
            trash_project,
            restore_project,
            move_project,
            add_area,
            set_area_local,
            add_issue,
            issues::issue_settings,
            issues::connect_github,
            issues::connect_gitlab,
            issues::disconnect,
            issues::set_issue_option,
            issues::assigned_issues,
            set_project_local,
            rename_area,
            delete_area,
            move_area,
            parse_dates,
            quick::close_quick,
            accent::accent_color,
            glass::sidebar_glass,
            sync::sync_status,
            sync::sync_now,
            sync::stop_sync,
            sync::choose_sync_folder,
            setting,
            set_setting,
        ])
        // like other Mac apps, closing the main window only hides it, and the Dock icon brings it back
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if cfg!(target_os = "macos") && window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { has_visible_windows: false, .. } = event {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
