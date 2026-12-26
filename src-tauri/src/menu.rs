use crate::strings::strings;
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, State, Wry};

pub struct SidebarItem(MenuItem<Wry>);

fn sidebar_text(hidden: bool) -> &'static str {
    if hidden { strings().show_sidebar } else { strings().hide_sidebar }
}

#[tauri::command]
pub fn sidebar_hidden(item: State<SidebarItem>, hidden: bool) {
    let _ = item.0.set_text(sidebar_text(hidden));
}

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = strings();
    let item = |id: &str, text: &str, accel: Option<&str>| MenuItem::with_id(app, id, text, true, accel);
    let sep = || PredefinedMenuItem::separator(app);

    let about = AboutMetadata { name: Some("Rydd".into()), ..Default::default() };
    let app_menu = Submenu::with_items(
        app,
        "Rydd",
        true,
        &[
            &PredefinedMenuItem::about(app, Some(s.about), Some(about))?,
            &sep()?,
            &item("settings", s.settings_menu, Some("CmdOrCtrl+,"))?,
            &sep()?,
            &PredefinedMenuItem::services(app, Some(s.services))?,
            &sep()?,
            &PredefinedMenuItem::hide(app, Some(s.hide))?,
            &PredefinedMenuItem::hide_others(app, Some(s.hide_others))?,
            &PredefinedMenuItem::show_all(app, Some(s.show_all))?,
            &sep()?,
            &PredefinedMenuItem::quit(app, Some(s.quit_rydd))?,
        ],
    )?;
    #[cfg(target_os = "macos")]
    app_menu.insert(&item("install-command", s.install_command, None)?, 3)?;

    let file = Submenu::with_items(
        app,
        s.file,
        true,
        &[
            &item("new-todo", s.new_todo, Some("CmdOrCtrl+N"))?,
            &item("new-heading", s.new_heading, Some("CmdOrCtrl+Shift+N"))?,
            &item("new-project", s.new_project, Some("CmdOrCtrl+Alt+N"))?,
            &item("new-area", s.new_area, None)?,
            &sep()?,
            &item("add-issue", s.add_issue, None)?,
            &sep()?,
            &item("print", s.print, Some("CmdOrCtrl+P"))?,
            &sep()?,
            &PredefinedMenuItem::close_window(app, Some(s.close_window))?,
        ],
    )?;

    let edit = Submenu::with_items(
        app,
        s.edit,
        true,
        &[
            // not the system ones, which only know about text fields
            &item("undo", s.undo, Some("CmdOrCtrl+Z"))?,
            &item("redo", s.redo, Some("CmdOrCtrl+Shift+Z"))?,
            &sep()?,
            &PredefinedMenuItem::cut(app, Some(s.cut))?,
            &PredefinedMenuItem::copy(app, Some(s.copy))?,
            &PredefinedMenuItem::paste(app, Some(s.paste))?,
            &PredefinedMenuItem::select_all(app, Some(s.select_all))?,
            &sep()?,
            &item("find", s.quick_find, Some("CmdOrCtrl+F"))?,
            &sep()?,
            &item("duplicate", s.duplicate, Some("CmdOrCtrl+D"))?,
            &item("delete", s.delete, None)?,
        ],
    )?;

    let items = Submenu::with_items(
        app,
        s.items,
        true,
        &[
            &item("complete", s.complete, Some("CmdOrCtrl+K"))?,
            &item("cancel", s.cancel, Some("CmdOrCtrl+Alt+K"))?,
            &sep()?,
            &item("today", s.start_today, Some("CmdOrCtrl+T"))?,
            &item("evening", s.start_evening, Some("CmdOrCtrl+E"))?,
            &item("anytime", s.start_anytime, Some("CmdOrCtrl+R"))?,
            &item("someday", s.start_someday, Some("CmdOrCtrl+O"))?,
            &item("when", s.when, Some("CmdOrCtrl+S"))?,
            &item("deadline", s.deadline, Some("CmdOrCtrl+Shift+D"))?,
            &item("repeat", s.repeat, Some("CmdOrCtrl+Shift+R"))?,
            &item("move", s.move_to, Some("CmdOrCtrl+Shift+M"))?,
        ],
    )?;

    let toggle = item("toggle-sidebar", sidebar_text(false), Some(if cfg!(target_os = "macos") { "Ctrl+Cmd+S" } else { "Ctrl+Alt+S" }))?;
    app.manage(SidebarItem(toggle.clone()));
    let view = Submenu::with_items(
        app,
        s.view,
        true,
        &[
            &item("go-inbox", s.inbox, Some("CmdOrCtrl+1"))?,
            &item("go-today", s.today, Some("CmdOrCtrl+2"))?,
            &item("go-upcoming", s.upcoming, Some("CmdOrCtrl+3"))?,
            &item("go-anytime", s.anytime, Some("CmdOrCtrl+4"))?,
            &item("go-someday", s.someday, Some("CmdOrCtrl+5"))?,
            &item("go-logbook", s.logbook, Some("CmdOrCtrl+6"))?,
            &sep()?,
            &toggle,
            &sep()?,
            &PredefinedMenuItem::fullscreen(app, Some(s.full_screen))?,
        ],
    )?;

    // Tauri's ids, so macOS fills these in
    let window = Submenu::with_id_and_items(
        app,
        tauri::menu::WINDOW_SUBMENU_ID,
        s.window,
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(s.minimize))?,
            &PredefinedMenuItem::maximize(app, Some(s.zoom))?,
            &sep()?,
            &PredefinedMenuItem::bring_all_to_front(app, Some(s.bring_all_to_front))?,
        ],
    )?;

    let help = Submenu::with_id_and_items(app, tauri::menu::HELP_SUBMENU_ID, s.help, true, &[])?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &items, &view, &window, &help])
}
