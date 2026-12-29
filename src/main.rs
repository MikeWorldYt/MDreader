//! Entry point. Kept tiny so everything else is reachable from `tests/`.
#![windows_subsystem = "windows"]

use std::io;
use std::process::ExitCode;

use mdreader::cli::{self, Command};
use mdreader::{app, association, dialog, drawing};

fn main() -> ExitCode {
    match cli::parse(std::env::args_os().skip(1)) {
        Command::Show(path) => {
            let Err(error) = app::run(path);
            dialog::show_startup_error(error.as_ref());
            ExitCode::FAILURE
        }
        Command::Draw => {
            drawing::run();
            ExitCode::SUCCESS
        }
        Command::Register => finish(association::register_for_user(), dialog::REGISTERED),
        Command::Unregister => finish(association::unregister_for_user(), dialog::UNREGISTERED),
    }
}

fn finish(result: io::Result<()>, done: &str) -> ExitCode {
    match result {
        Ok(()) => {
            dialog::show_setup_done(done);
            ExitCode::SUCCESS
        }
        Err(error) => {
            dialog::show_setup_error(&error);
            ExitCode::FAILURE
        }
    }
}
