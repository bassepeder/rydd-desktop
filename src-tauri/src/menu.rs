use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, State, Wry};

pub struct SidebarItem(MenuItem<Wry>);

fn sidebar_text(hidden: bool) -> &'static str {
    match (hidden, crate::norwegian()) {
        (false, false) => "Hide Sidebar",
        (true, false) => "Show Sidebar",
        (false, true) => "Skjul sidepanel",
        (true, true) => "Vis sidepanel",
    }
}

#[tauri::command]
pub fn sidebar_hidden(item: State<SidebarItem>, hidden: bool) {
    let _ = item.0.set_text(sidebar_text(hidden));
}

pub fn build(app: &AppHandle, norwegian: bool) -> tauri::Result<Menu<Wry>> {
    let tr = |en: &'static str, nb: &'static str| if norwegian { nb } else { en };
    let item = |id: &str, text: &str, accel: Option<&str>| MenuItem::with_id(app, id, text, true, accel);
    let sep = || PredefinedMenuItem::separator(app);

    let about = AboutMetadata { name: Some("Rydd".into()), ..Default::default() };
    let app_menu = Submenu::with_items(
        app,
        "Rydd",
        true,
        &[
            &PredefinedMenuItem::about(app, Some(tr("About Rydd", "Om Rydd")), Some(about))?,
            &sep()?,
            &item("settings", tr("Settings…", "Innstillinger…"), Some("CmdOrCtrl+,"))?,
            &sep()?,
            &PredefinedMenuItem::services(app, Some(tr("Services", "Tjenester")))?,
            &sep()?,
            &PredefinedMenuItem::hide(app, Some(tr("Hide Rydd", "Skjul Rydd")))?,
            &PredefinedMenuItem::hide_others(app, Some(tr("Hide Others", "Skjul andre")))?,
            &PredefinedMenuItem::show_all(app, Some(tr("Show All", "Vis alle")))?,
            &sep()?,
            &PredefinedMenuItem::quit(app, Some(tr("Quit Rydd", "Avslutt Rydd")))?,
        ],
    )?;
    #[cfg(target_os = "macos")]
    app_menu.insert(&item("install-command", tr("Install Command Line Tool…", "Installer kommandolinjeverktøy…"), None)?, 3)?;

    let file = Submenu::with_items(
        app,
        tr("File", "Arkiv"),
        true,
        &[
            &item("new-todo", tr("New To-Do", "Nytt gjøremål"), Some("CmdOrCtrl+N"))?,
            &item("new-heading", tr("New Heading", "Ny overskrift"), Some("CmdOrCtrl+Shift+N"))?,
            &item("new-project", tr("New Project", "Nytt prosjekt"), Some("CmdOrCtrl+Alt+N"))?,
            &item("new-area", tr("New Area", "Nytt område"), None)?,
            &sep()?,
            &item("add-issue", tr("Add from GitHub or GitLab…", "Legg til fra GitHub eller GitLab …"), None)?,
            &sep()?,
            &item("print", tr("Print…", "Skriv ut …"), Some("CmdOrCtrl+P"))?,
            &sep()?,
            &PredefinedMenuItem::close_window(app, Some(tr("Close Window", "Lukk vindu")))?,
        ],
    )?;

    let edit = Submenu::with_items(
        app,
        tr("Edit", "Rediger"),
        true,
        &[
            // not the system ones, which only know about text fields
            &item("undo", tr("Undo", "Angre"), Some("CmdOrCtrl+Z"))?,
            &item("redo", tr("Redo", "Gjør om"), Some("CmdOrCtrl+Shift+Z"))?,
            &sep()?,
            &PredefinedMenuItem::cut(app, Some(tr("Cut", "Klipp ut")))?,
            &PredefinedMenuItem::copy(app, Some(tr("Copy", "Kopier")))?,
            &PredefinedMenuItem::paste(app, Some(tr("Paste", "Lim inn")))?,
            &PredefinedMenuItem::select_all(app, Some(tr("Select All", "Merk alt")))?,
            &sep()?,
            &item("find", tr("Quick Find", "Hurtigsøk"), Some("CmdOrCtrl+F"))?,
            &sep()?,
            &item("duplicate", tr("Duplicate To-Do", "Dupliser gjøremål"), Some("CmdOrCtrl+D"))?,
            &item("delete", tr("Delete To-Do", "Slett gjøremål"), None)?,
        ],
    )?;

    let items = Submenu::with_items(
        app,
        tr("Items", "Gjøremål"),
        true,
        &[
            &item("complete", tr("Complete", "Fullfør"), Some("CmdOrCtrl+K"))?,
            &item("cancel", tr("Cancel", "Avlys"), Some("CmdOrCtrl+Alt+K"))?,
            &sep()?,
            &item("today", tr("Start Today", "Start i dag"), Some("CmdOrCtrl+T"))?,
            &item("evening", tr("Start This Evening", "Start i kveld"), Some("CmdOrCtrl+E"))?,
            &item("anytime", tr("Start Anytime", "Start når som helst"), Some("CmdOrCtrl+R"))?,
            &item("someday", tr("Start Someday", "Start en gang"), Some("CmdOrCtrl+O"))?,
            &item("when", tr("When…", "Når…"), Some("CmdOrCtrl+S"))?,
            &item("deadline", tr("Deadline…", "Frist…"), Some("CmdOrCtrl+Shift+D"))?,
            &item("repeat", tr("Repeat…", "Gjenta…"), Some("CmdOrCtrl+Shift+R"))?,
            &item("move", tr("Move…", "Flytt…"), Some("CmdOrCtrl+Shift+M"))?,
        ],
    )?;

    let toggle = item("toggle-sidebar", sidebar_text(false), Some(if cfg!(target_os = "macos") { "Ctrl+Cmd+S" } else { "Ctrl+Alt+S" }))?;
    app.manage(SidebarItem(toggle.clone()));
    let view = Submenu::with_items(
        app,
        tr("View", "Vis"),
        true,
        &[
            &item("go-inbox", tr("Inbox", "Innboks"), Some("CmdOrCtrl+1"))?,
            &item("go-today", tr("Today", "I dag"), Some("CmdOrCtrl+2"))?,
            &item("go-upcoming", tr("Upcoming", "Kommende"), Some("CmdOrCtrl+3"))?,
            &item("go-anytime", tr("Anytime", "Når som helst"), Some("CmdOrCtrl+4"))?,
            &item("go-someday", tr("Someday", "En gang"), Some("CmdOrCtrl+5"))?,
            &item("go-logbook", tr("Logbook", "Loggbok"), Some("CmdOrCtrl+6"))?,
            &sep()?,
            &toggle,
            &sep()?,
            &PredefinedMenuItem::fullscreen(app, Some(tr("Enter Full Screen", "Bruk fullskjerm")))?,
        ],
    )?;

    // Tauri's ids, so macOS fills these in
    let window = Submenu::with_id_and_items(
        app,
        tauri::menu::WINDOW_SUBMENU_ID,
        tr("Window", "Vindu"),
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some(tr("Minimize", "Minimer")))?,
            &PredefinedMenuItem::maximize(app, Some(tr("Zoom", "Zoom")))?,
            &sep()?,
            &PredefinedMenuItem::bring_all_to_front(app, Some(tr("Bring All to Front", "Legg alle fremst")))?,
        ],
    )?;

    let help = Submenu::with_id_and_items(app, tauri::menu::HELP_SUBMENU_ID, tr("Help", "Hjelp"), true, &[])?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &items, &view, &window, &help])
}
