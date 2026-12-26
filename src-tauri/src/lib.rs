mod accent;
mod calendar;
mod commands;
mod glass;
mod issues;
mod menu;
mod quick;
mod reminders;
mod seal;
mod settings;
mod sync;
#[cfg(target_os = "macos")]
pub mod terminal;

use commands::*;
use rydd_core::db::OpenError;
use std::sync::Mutex;
use tauri::{Emitter, Manager};
use tauri::plugin::Builder as PluginBuilder;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_window_state::StateFlags;

pub fn locale() -> String {
    sys_locale::get_locale().unwrap_or_else(|| "en".into())
}

pub(crate) fn norwegian() -> bool {
    let locale = locale();
    ["nb", "nn", "no"].iter().any(|l| locale.starts_with(l))
}

fn ask_to_update(app: &tauri::AppHandle, norwegian: bool) {
    let (title, text, quit) = if norwegian {
        ("Oppdater Rydd", "Gjøremålene dine ble sist brukt i en nyere versjon av Rydd. Installer den nyeste versjonen for å åpne dem her.", "Avslutt")
    } else {
        ("Update Rydd", "Your to-dos were last used in a newer version of Rydd. Install the latest version to open them here.", "Quit")
    };
    // an empty window behind the message looks like everything is gone
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.destroy();
    }
    let handle = app.clone();
    app.dialog().message(text).title(title).buttons(MessageDialogButtons::OkCustom(quit.into())).show(move |_| handle.exit(0));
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
                    "window.__RYDD_LOCALE__ = {}; window.__RYDD_GLASS__ = {}; window.__RYDD_HIDDEN__ = {};",
                    serde_json::to_string(&locale).unwrap(),
                    glass::supported(),
                    // opened at login on a Mac, it waits in the Dock for reminders
                    cfg!(target_os = "macos") && std::env::args().any(|a| a == "--hidden")
                ))
                .build(),
        )
        .menu(move |app| menu::build(app, norwegian))
        .on_menu_event(|app, event| {
            match event.id().0.as_str() {
                "settings" => {
                    let _ = settings::open(app);
                }
                #[cfg(target_os = "macos")]
                "install-command" => terminal::install(app),
                id => {
                    let _ = app.emit("menu", id);
                }
            }
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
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
        .setup(move |app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let store = match rydd_core::Store::open(&dir.join("rydd.db")) {
                Err(OpenError::Newer) => {
                    ask_to_update(app.handle(), norwegian);
                    return Ok(());
                }
                store => store?,
            };
            store.tidy()?;
            app.manage(Db(Mutex::new(store)));
            watch(app.handle());
            sync::start(app.handle());
            issues::start(app.handle());
            reminders::start(app.handle());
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
            open_link,
            print_list,
            add_task,
            set_title,
            set_notes,
            schedule,
            set_deadline,
            set_repeat,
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
            rename_tag,
            delete_tag,
            add_heading,
            rename_heading,
            delete_heading,
            add_project,
            task_to_project,
            heading_to_project,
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
            calendar::calendar_settings,
            calendar::set_calendar,
            calendar::show_calendar,
            calendar::calendar_events,
            glass::sidebar_glass,
            menu::sidebar_hidden,
            sync::sync_status,
            sync::sync_now,
            sync::stop_sync,
            sync::choose_sync_folder,
            sync::enter_sync_code,
            setting,
            set_setting,
            settings::at_login,
            settings::set_at_login,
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
            // without a window, wait for the message about updating
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = &event {
                if app.try_state::<Db>().is_none() {
                    api.prevent_exit();
                }
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { has_visible_windows: false, .. } = event {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        });
}
