//! Entry point. Kept tiny so everything else is reachable from `tests/`.
#![windows_subsystem = "windows"]

use std::process::ExitCode;

use mdreader::{app, cli, dialog};

fn main() -> ExitCode {
    let path = cli::file_argument(std::env::args_os().skip(1));
    let Err(error) = app::run(path);
    dialog::show_startup_error(error.as_ref());
    ExitCode::FAILURE
}
