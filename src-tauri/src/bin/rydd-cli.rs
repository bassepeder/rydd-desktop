// rydd.exe is a window program, so a terminal on Windows doesn't wait for it or show what it prints
fn main() {
    let mut args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    if args.is_empty() {
        args.push("--help".into());
    }
    std::process::exit(rydd_cli::run(&args, &rydd_lib::locale(), env!("CARGO_PKG_VERSION")));
}
