//! Adds MDreader to the "Open with" list of .md and .mdx files, for the current user only.
//! Windows lets nobody but the user choose the default program, so this never tries to.

use std::ffi::OsString;
use std::path::Path;
use std::{env, io};

use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use winreg::enums::KEY_SET_VALUE;
use winreg::{HKCU, RegKey};

const NAME: &str = "MDreader";
const DESCRIPTION: &str = "Lightweight read-only Markdown viewer";
const PROGRAM: &str = r"Software\MDreader";
const CAPABILITIES: &str = r"Software\MDreader\Capabilities";
/// Shared with every other program: only the value called `NAME` is ours.
const REGISTERED: &str = r"Software\RegisteredApplications";

struct FileType {
    extension: &'static str,
    prog_id: &'static str,
    description: &'static str,
}

const FILE_TYPES: [FileType; 2] = [
    FileType {
        extension: ".md",
        prog_id: "MDreader.md",
        description: "Markdown Document",
    },
    FileType {
        extension: ".mdx",
        prog_id: "MDreader.mdx",
        description: "MDX Document",
    },
];

impl FileType {
    fn class(&self) -> String {
        format!(r"Software\Classes\{}", self.prog_id)
    }

    /// Shared with every other program: only the value called `prog_id` is ours.
    fn open_with(&self) -> String {
        format!(r"Software\Classes\{}\OpenWithProgids", self.extension)
    }
}

pub fn register_for_user() -> io::Result<()> {
    register(HKCU, &env::current_exe()?)?;
    notify_explorer();
    Ok(())
}

pub fn unregister_for_user() -> io::Result<()> {
    unregister(HKCU)?;
    notify_explorer();
    Ok(())
}

/// `root` is `HKEY_CURRENT_USER`, or a scratch key in tests.
pub fn register(root: &RegKey, exe: &Path) -> io::Result<()> {
    for file_type in &FILE_TYPES {
        let (class, _) = root.create_subkey(file_type.class())?;
        class.set_value("", &file_type.description)?;
        let (icon, _) = class.create_subkey("DefaultIcon")?;
        icon.set_value("", &quoted(exe, ",0"))?;
        let (command, _) = class.create_subkey(r"shell\open\command")?;
        command.set_value("", &quoted(exe, " \"%1\""))?;
    }
    let (capabilities, _) = root.create_subkey(CAPABILITIES)?;
    capabilities.set_value("ApplicationName", &NAME)?;
    capabilities.set_value("ApplicationDescription", &DESCRIPTION)?;
    let (associations, _) = capabilities.create_subkey("FileAssociations")?;
    for file_type in &FILE_TYPES {
        associations.set_value(file_type.extension, &file_type.prog_id)?;
    }
    // Last, so that Windows never finds a program that is only half registered.
    for file_type in &FILE_TYPES {
        let (open_with, _) = root.create_subkey(file_type.open_with())?;
        open_with.set_value(file_type.prog_id, &"")?;
    }
    let (registered, _) = root.create_subkey(REGISTERED)?;
    registered.set_value(NAME, &CAPABILITIES)
}

/// Shared keys stay even if they are now empty, because nothing says who created them.
/// A failed step does not stop the others; the first error is returned.
pub fn unregister(root: &RegKey) -> io::Result<()> {
    let mut result = delete_value(root, REGISTERED, NAME);
    for file_type in &FILE_TYPES {
        // The argument of `and` is evaluated even after an error.
        result = result
            .and(delete_value(
                root,
                &file_type.open_with(),
                file_type.prog_id,
            ))
            .and(ignore_missing(root.delete_subkey_all(file_type.class())));
    }
    result
        .and(ignore_missing(root.delete_subkey_all(CAPABILITIES)))
        .and(ignore_missing(delete_if_empty(root, PROGRAM)))
}

fn quoted(exe: &Path, rest: &str) -> OsString {
    let mut text = OsString::from("\"");
    text.push(exe);
    text.push("\"");
    text.push(rest);
    text
}

fn delete_if_empty(root: &RegKey, key: &str) -> io::Result<()> {
    let info = root.open_subkey(key)?.query_info()?;
    if info.sub_keys == 0 && info.values == 0 {
        root.delete_subkey(key)?;
    }
    Ok(())
}

fn delete_value(root: &RegKey, key: &str, name: &str) -> io::Result<()> {
    ignore_missing(
        root.open_subkey_with_flags(key, KEY_SET_VALUE)
            .and_then(|key| key.delete_value(name)),
    )
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Without this Explorer shows the change only after the next sign-in.
fn notify_explorer() {
    // SAFETY: this event takes no item pointers.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
