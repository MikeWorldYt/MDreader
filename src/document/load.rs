//! Reads a file from disk and maps every failure to a reason the user can act on.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use super::{Document, LoadError, encoding};

/// A plain-text page of this size takes about six seconds to appear.
pub const MAX_SIZE: u64 = 100 * 1024 * 1024;

const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;

pub fn load(path: &Path) -> Result<Document, LoadError> {
    // Windows reports "access denied" when a folder is read as a file.
    if path.is_dir() {
        return Err(LoadError::Folder);
    }
    let bytes = read(path, MAX_SIZE)?;
    let decoded = encoding::decode(bytes)?;
    let notice = decoded.notice();
    let mut document = Document::new(path, decoded.text);
    if let Some(notice) = notice {
        document.add_notice(notice);
    }
    Ok(document)
}

/// Returns `LoadError::TooLarge` above `limit` bytes.
pub fn read(path: &Path, limit: u64) -> Result<Vec<u8>, LoadError> {
    let to_load_error = |error| read_error(&error);
    let file = File::open(path).map_err(to_load_error)?;
    let size = file.metadata().map_err(to_load_error)?.len();
    if size > limit {
        return Err(LoadError::TooLarge(size, limit));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or_default());
    // The file may grow while it is read.
    let read = file.take(limit + 1).read_to_end(&mut bytes);
    match read.map_err(to_load_error)? as u64 {
        size if size > limit => Err(LoadError::TooLarge(size, limit)),
        _ => Ok(bytes),
    }
}

pub fn read_error(error: &io::Error) -> LoadError {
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
        assert!(document.is_ok_and(|document| document.text().starts_with("# BOM")));
    }

    #[test]
    fn explains_why_a_file_cannot_be_read() {
        assert_eq!(
            load(&fixture("missing.md")).err(),
            Some(LoadError::NotFound)
        );
        assert_eq!(load(&fixture("")).err(), Some(LoadError::Folder));
        assert_eq!(load(&fixture("binary.md")).err(), Some(LoadError::NotText));
    }

    #[test]
    fn refuses_files_over_the_limit_and_says_why() {
        let error = read(&fixture("bom.md"), 5).err();
        assert!(matches!(error, Some(LoadError::TooLarge(size, 5)) if size > 5));
        assert_eq!(
            LoadError::TooLarge(100 * 1024 * 1024 + 1, 100 * 1024 * 1024).to_string(),
            "The file is too large: 100.1 MB. The limit is 100 MB."
        );
    }
}
