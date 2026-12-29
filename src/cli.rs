//! Turns the command line into what the program has to do.
//! Explorer starts one process per file, so only the first argument matters.

use std::ffi::OsString;
use std::path::{self, PathBuf};

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Show(Option<PathBuf>),
    Register,
    Unregister,
    Draw,
}

/// For the processes in `drawing`, which this program starts itself.
pub const DRAW: &str = "--draw";

/// A file with the name of an option can still be opened as `.\--register`.
pub fn parse(mut args: impl Iterator<Item = OsString>) -> Command {
    let Some(given) = args.next() else {
        return Command::Show(None);
    };
    if given == "--register" {
        return Command::Register;
    }
    if given == "--unregister" {
        return Command::Unregister;
    }
    if given == DRAW {
        return Command::Draw;
    }
    let given = PathBuf::from(given);
    // A path that cannot be made absolute still reaches the error screen.
    Command::Show(Some(path::absolute(&given).unwrap_or(given)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(arguments: &[&str]) -> Command {
        parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn no_argument_means_no_file() {
        assert_eq!(command(&[]), Command::Show(None));
    }

    #[test]
    fn relative_paths_become_absolute() {
        for name in ["a b.md", "--register.md", r".\--register"] {
            let Command::Show(Some(path)) = command(&[name]) else {
                panic!("{name} is a file");
            };
            assert!(path.is_absolute() && path.ends_with(name.trim_start_matches(r".\")));
        }
    }

    #[test]
    fn options_count_only_as_the_first_argument() {
        assert_eq!(command(&["--register"]), Command::Register);
        assert_eq!(command(&["--unregister"]), Command::Unregister);
        assert_eq!(command(&["--draw"]), Command::Draw);
        assert!(matches!(
            command(&["a.md", "--register"]),
            Command::Show(Some(_))
        ));
    }
}
