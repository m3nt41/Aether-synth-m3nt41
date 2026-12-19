#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod storage;

fn main() {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    let stress = command
        .as_deref()
        .is_some_and(|arg| arg == "--diagnose-load");
    if stress || command.as_deref().is_some_and(|arg| arg == "--diagnose") {
        let Some(path) = args.next() else {
            std::process::exit(2)
        };
        let load_seconds = stress.then(|| {
            args.next().map_or(30, |arg| {
                arg.to_str()
                    .and_then(|value| value.parse::<u64>().ok())
                    .filter(|seconds| (5..=180).contains(seconds))
                    .unwrap_or_else(|| std::process::exit(2))
            })
        });
        let buffer = if stress {
            args.next().map(|arg| {
                arg.to_str()
                    .and_then(|value| value.parse::<u32>().ok())
                    .filter(|frames| *frames > 0)
                    .unwrap_or_else(|| std::process::exit(2))
            })
        } else {
            None
        };
        if let Err(error) = audio::diagnose(std::path::Path::new(&path), load_seconds, buffer) {
            eprintln!("{error}");
            std::process::exit(1);
        }
    } else {
        storage::run();
    }
}
