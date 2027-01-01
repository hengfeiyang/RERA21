//! Command-line compatibility for testing the same installer as the desktop UI.
use rera21_assets::install::{check_directory, install};
use rera21_profiles::classic::RA2;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let names = RA2.module.required_local_archives;
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [op, dir] if op == "check" => check_directory(Path::new(dir), names).map(|_| ()),
        [op, src, dest] if op == "install" => {
            install(Path::new(src), Path::new(dest), names, |_| Ok(())).map(|_| ())
        }
        _ => Err("expected check DIR or install ZIP NEW_DIRECTORY".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Game data: {error}");
            ExitCode::FAILURE
        }
    }
}
