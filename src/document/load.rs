//! Reads a file from disk and maps every failure to a reason the user can act on.

use std::fs;
use std::io;
use std::path::Path;

use super::{Document, LoadError, display_name};

const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;

pub fn load(path: &Path) -> Result<Document, LoadError> {
    // Windows reports "access denied" when a folder is read as a file.
    if path.is_dir() {
        return Err(LoadError::Folder);
    }
    let bytes = fs::read(path).map_err(|error| read_error(&error))?;
    let text = String::from_utf8(bytes).map_err(|_| LoadError::NotUtf8)?;
    let text = match text.strip_prefix('\u{feff}') {
        Some(without_bom) => without_bom.to_owned(),
        None => text,
    };
    Ok(Document {
        name: display_name(path),
        text,
    })
}

fn read_error(error: &io::Error) -> LoadError {
    match (error.kind(), error.raw_os_error()) {
        (_, Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)) => LoadError::InUse,
        (io::ErrorKind::NotFound, _) => LoadError::NotFound,
        (io::ErrorKind::PermissionDenied, _) => LoadError::AccessDenied,
        (_, code) => LoadError::Other(code),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn removes_the_utf8_bom() {
        let document = load(&fixture("bom.md"));
        assert!(document.is_ok_and(|document| document.text.starts_with("# BOM")));
    }

    #[test]
    fn explains_why_a_file_cannot_be_read() {
        assert_eq!(
            load(&fixture("missing.md")).err(),
            Some(LoadError::NotFound)
        );
        assert_eq!(load(&fixture("")).err(), Some(LoadError::Folder));
        assert_eq!(
            load(&fixture("invalid-utf8.md")).err(),
            Some(LoadError::NotUtf8)
        );
    }
}
