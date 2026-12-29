//! Writes a file so that a crash or a full disk leaves either the old content or the new one,
//! never a part of it.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;

use windows::Win32::Storage::FileSystem::{REPLACE_FILE_FLAGS, ReplaceFileW};
use windows::core::{HSTRING, PCWSTR};

const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;

/// Only so that many files with this name can be left over.
const ATTEMPTS: u32 = 100;

#[derive(Debug)]
pub struct Failure {
    pub error: io::Error,
    /// Where the new content is, when the old file is gone and this could not take its place.
    pub kept: Option<PathBuf>,
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self { error, kept: None }
    }
}

pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    // A link must stay a link, so the file it points to is replaced.
    let path = &fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let (mut file, temporary) = create_beside(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let Err(error) = written.and_then(|()| swap(path, &temporary)) else {
        return Ok(());
    };
    // Windows may remove the old file and then fail to rename the new one.
    let kept = !path.exists() && fs::read(&temporary).is_ok_and(|content| content == bytes);
    if !kept {
        let _ = fs::remove_file(&temporary);
    }
    Err(Failure {
        error,
        kept: kept.then_some(temporary),
    })
}

fn create_beside(path: &Path) -> io::Result<(File, PathBuf)> {
    let name = path.file_name().ok_or(io::ErrorKind::InvalidInput)?;
    for attempt in 0..ATTEMPTS {
        let mut temporary = OsString::from(".");
        temporary.push(name);
        temporary.push(format!(".{}-{attempt}.tmp", process::id()));
        let temporary = path.with_file_name(temporary);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((file, temporary)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

/// `ReplaceFileW` keeps the attributes, permissions, creation date and streams of the old file.
fn swap(path: &Path, temporary: &Path) -> io::Result<()> {
    let (old, new) = (HSTRING::from(path), HSTRING::from(temporary));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let replaced = unsafe {
        ReplaceFileW(
            &old,
            &new,
            PCWSTR::null(),
            REPLACE_FILE_FLAGS::default(),
            None,
            None,
        )
    };
    let Err(error) = replaced else {
        return Ok(());
    };
    // The low half is the Windows error code.
    let code = error.code().0 & 0xFFFF;
    if [
        ERROR_ACCESS_DENIED,
        ERROR_SHARING_VIOLATION,
        ERROR_LOCK_VIOLATION,
    ]
    .contains(&code)
    {
        return Err(io::Error::from_raw_os_error(code));
    }
    // The old file is missing, or its disk has no support for this.
    fs::rename(temporary, path)
}
