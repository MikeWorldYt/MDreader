//! Copies who may use a file. New files get the permissions of their folder, so the text of a
//! private file could otherwise be read by others until it is in its place.

use std::io;
use std::path::Path;

use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetFileSecurityW, PSECURITY_DESCRIPTOR, SetFileSecurityW,
};
use windows::core::HSTRING;

/// A security descriptor. Made of `u64` because Windows expects it to be aligned.
pub struct Permissions(pub(super) Vec<u64>);

impl Permissions {
    pub fn of(path: &Path) -> io::Result<Self> {
        let path = HSTRING::from(path);
        let what = DACL_SECURITY_INFORMATION.0;
        let mut size = 0;
        // SAFETY: the string is NUL-terminated and nothing is written without a buffer.
        let _ = unsafe { GetFileSecurityW(&path, what, None, 0, &mut size) };
        if size == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut buffer = vec![0u64; size.div_ceil(8) as usize];
        let descriptor = PSECURITY_DESCRIPTOR(buffer.as_mut_ptr().cast());
        // SAFETY: the buffer has at least `size` bytes.
        let is_read = unsafe { GetFileSecurityW(&path, what, Some(descriptor), size, &mut size) };
        if is_read.as_bool() {
            Ok(Self(buffer))
        } else {
            Err(io::Error::last_os_error())
        }
    }

    pub fn apply(&self, path: &Path) -> io::Result<()> {
        let descriptor = PSECURITY_DESCRIPTOR(self.0.as_ptr().cast_mut().cast());
        // SAFETY: the descriptor came from Windows and is only read.
        let is_set = unsafe {
            SetFileSecurityW(&HSTRING::from(path), DACL_SECURITY_INFORMATION, descriptor)
        };
        if is_set.as_bool() {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}
