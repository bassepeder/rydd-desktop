use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const LINK: &str = "/usr/local/bin/rydd";
// the folder belongs to the system, so macOS asks for a password
const SCRIPT: &str = r#"on run argv
do shell script "mkdir -p " & quoted form of item 1 of argv & " && ln -sfn " & quoted form of item 2 of argv & " " & quoted form of item 3 of argv with prompt (item 4 of argv) with administrator privileges
end run"#;

#[derive(Debug, PartialEq)]
enum Found {
    Nothing,
    Installed,
    OldLink,
    SomethingElse,
}

fn look(link: &Path, program: &Path) -> Found {
    if link.symlink_metadata().is_err() {
        return Found::Nothing;
    }
    match std::fs::read_link(link) {
        Ok(to) if to == program => Found::Installed,
        Ok(to) if to.ends_with("Contents/MacOS/rydd") => Found::OldLink,
        _ => Found::SomethingElse,
    }
}

fn app_around(program: &Path) -> Option<PathBuf> {
    program.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

// a link to a disk image, or to where macOS runs downloads from, stops working
fn stays_put(program: &Path) -> bool {
    app_around(program).is_some() && !program.starts_with("/Volumes") && !program.components().any(|c| c.as_os_str() == "AppTranslocation")
}

pub fn install(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let tr = |en: &'static str, nb: &'static str| if crate::norwegian() { nb } else { en };
        let say = |kind: MessageDialogKind, title: &str, text: &str| app.dialog().message(text).title(title).kind(kind).show(|_| {});
        let failed = tr("Couldn’t Install the Command", "Kunne ikke installere kommandoen");
        let Ok(program) = std::env::current_exe() else { return };
        if !stays_put(&program) {
            let text = tr(
                "Move Rydd to the Applications folder and open it from there first.",
                "Flytt Rydd til Programmer-mappen og åpne den derfra først.",
            );
            return say(MessageDialogKind::Warning, failed, text);
        }
        let link = Path::new(LINK);
        match look(link, &program) {
            Found::Installed => {}
            Found::SomethingElse => {
                let text = tr("There’s already another rydd in /usr/local/bin.", "Det ligger allerede en annen rydd i /usr/local/bin.");
                return say(MessageDialogKind::Warning, failed, text);
            }
            Found::Nothing | Found::OldLink => {
                let prompt =
                    tr("Rydd wants to add the rydd command to /usr/local/bin.", "Rydd vil legge kommandoen rydd i /usr/local/bin.");
                let out =
                    Command::new("/usr/bin/osascript").args(["-e", SCRIPT, "/usr/local/bin"]).arg(&program).args([LINK, prompt]).output();
                if look(link, &program) != Found::Installed {
                    let error = out.map_or_else(|e| e.to_string(), |o| String::from_utf8_lossy(&o.stderr).trim().to_string());
                    // canceled in the password prompt
                    if error.contains("-128") {
                        return;
                    }
                    return say(MessageDialogKind::Error, failed, &error);
                }
            }
        }
        let text = tr("Open a new terminal window and try: rydd today", "Åpne et nytt terminalvindu og prøv: rydd today");
        say(MessageDialogKind::Info, tr("The rydd Command Is Installed", "Kommandoen rydd er installert"), text);
    });
}

// macOS doesn't find the app around the program when it starts through the link
pub fn open_from_link() -> bool {
    let Ok(program) = std::env::current_exe() else { return false };
    if app_around(&program).is_some() {
        return false;
    }
    let Some(app) = program.canonicalize().ok().and_then(|p| app_around(&p)) else { return false };
    Command::new("/usr/bin/open").arg(app).status().is_ok_and(|s| s.success())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn only_replaces_its_own_old_links() {
        let dir = std::env::temp_dir().join(format!("rydd-link-{}", rydd_core::model::new_uid()));
        std::fs::create_dir(&dir).unwrap();
        let link = dir.join("rydd");
        let program = Path::new("/Applications/Rydd.app/Contents/MacOS/rydd");
        assert_eq!(look(&link, program), Found::Nothing);
        symlink("/Users/me/Downloads/Rydd.app/Contents/MacOS/rydd", &link).unwrap();
        assert_eq!(look(&link, program), Found::OldLink);
        std::fs::remove_file(&link).unwrap();
        symlink(program, &link).unwrap();
        assert_eq!(look(&link, program), Found::Installed);
        std::fs::remove_file(&link).unwrap();
        symlink("/opt/homebrew/bin/other", &link).unwrap();
        assert_eq!(look(&link, program), Found::SomethingElse);
        std::fs::remove_file(&link).unwrap();
        std::fs::write(&link, "#!/bin/sh").unwrap();
        assert_eq!(look(&link, program), Found::SomethingElse);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_links_to_an_app_that_stays_where_it_is() {
        assert!(stays_put(Path::new("/Applications/Rydd.app/Contents/MacOS/rydd")));
        assert!(!stays_put(Path::new("/Volumes/Rydd/Rydd.app/Contents/MacOS/rydd")));
        assert!(!stays_put(Path::new("/private/var/folders/x/AppTranslocation/1/d/Rydd.app/Contents/MacOS/rydd")));
        assert!(!stays_put(Path::new("/Users/me/rydd/target/debug/rydd")));
    }
}
