//! Writes a file so that a crash or a full disk leaves either the old content or the new one,
//! never a part of it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process;

use windows::Win32::Storage::FileSystem::{REPLACE_FILE_FLAGS, ReplaceFileW};
use windows::core::{HSTRING, PCWSTR};

use super::permissions::Permissions;

/// The old file is missing, or its disk has no support for `ReplaceFileW`: invalid function,
/// file not found, not supported, invalid parameter.
const RENAME_INSTEAD: [i32; 4] = [1, 2, 50, 87];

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

/// `path` must not be a link, or the link would become a file.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    let (mut file, temporary) = create_beside(path)?;
    let of_folder = Permissions::of(&temporary);
    // Not every disk has permissions. `ReplaceFileW` copies them too, but only at the end.
    let _ = Permissions::of(path).and_then(|permissions| permissions.apply(&temporary));
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let Err(error) = written.and_then(|()| swap(path, &temporary)) else {
        return Ok(());
    };
    // Windows may remove the old file and then fail to rename the new one.
    let kept = !path.exists() && fs::read(&temporary).is_ok_and(|content| content == bytes);
    if !kept {
        // The permissions of the old file may forbid to delete it.
        let _ = of_folder.and_then(|permissions| permissions.apply(&temporary));
        let _ = fs::remove_file(&temporary);
    }
    Err(Failure {
        error,
        kept: kept.then_some(temporary),
    })
}

/// The name is short and does not depend on the one of the file, which may be as long as
/// Windows allows. Nobody else can open the new file before it has its permissions.
fn create_beside(path: &Path) -> io::Result<(File, PathBuf)> {
    for attempt in 0..ATTEMPTS {
        let temporary = path.with_file_name(format!(".mdr{}-{attempt}.tmp", process::id()));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(0)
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
    if RENAME_INSTEAD.contains(&code) {
        fs::rename(temporary, path)
    } else {
        Err(io::Error::from_raw_os_error(code))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn the_temporary_file_is_private_before_it_has_text() {
        let folder = std::env::temp_dir().join(format!("mdreader-replace-{}", process::id()));
        fs::create_dir_all(&folder).expect("folder is created");
        let path = folder.join("a.md");
        fs::write(&path, "old").expect("file is written");
        let user = std::env::var("USERNAME").expect("the user has a name");
        let grant = format!("{user}:F");
        let done = Command::new("icacls")
            .arg(&path)
            .args(["/inheritance:r", "/grant:r", &grant])
            .output();
        assert!(done.is_ok_and(|done| done.status.success()));

        let (file, temporary) = create_beside(&path).expect("file is created");
        let is_locked = File::open(&temporary).is_err();
        // The first part has a flag about inheritance that does not change who has access.
        let permissions = |path| {
            Permissions::of(path)
                .expect("has permissions")
                .0
                .split_off(1)
        };
        let before = permissions(&temporary);
        let applied = Permissions::of(&path).and_then(|own| own.apply(&temporary));
        let after = permissions(&temporary);
        drop(file);
        let expected = permissions(&path);
        fs::remove_dir_all(&folder).expect("folder is removed");

        applied.expect("permissions are applied");
        assert!(is_locked && before != expected);
        assert_eq!(after, expected);
    }
}
