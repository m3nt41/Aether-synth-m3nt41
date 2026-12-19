#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod storage;

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "--diagnose") {
        let Some(path) = args.next() else {
            std::process::exit(2)
        };
        if let Err(error) = audio::diagnose(std::path::Path::new(&path)) {
            eprintln!("{error}");
            std::process::exit(1);
        }
    } else {
        storage::run();
    }
}
