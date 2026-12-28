//! Turns the command line into the file to show.
//! Explorer starts one process per file, so only the first argument matters.

use std::ffi::OsString;
use std::path::{self, PathBuf};

pub fn file_argument(mut args: impl Iterator<Item = OsString>) -> Option<PathBuf> {
    let given = PathBuf::from(args.next()?);
    // A path that cannot be made absolute still reaches the error screen.
    Some(path::absolute(&given).unwrap_or(given))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_argument_means_no_file() {
        assert_eq!(file_argument(std::iter::empty()), None);
    }

    #[test]
    fn relative_paths_become_absolute() {
        let path = file_argument([OsString::from("a b.md")].into_iter());
        assert!(path.is_some_and(|path| path.is_absolute() && path.ends_with("a b.md")));
    }
}
