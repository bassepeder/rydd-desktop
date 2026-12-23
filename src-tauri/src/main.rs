// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if rydd_cli::wanted(&args) {
        std::process::exit(rydd_cli::run(&args, &rydd_lib::locale(), env!("CARGO_PKG_VERSION")));
    }
    #[cfg(target_os = "macos")]
    if args.is_empty() && rydd_lib::terminal::open_from_link() {
        return;
    }
    rydd_lib::run()
}
