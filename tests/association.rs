//! Checks every registry change against a scratch key, never against the real associations.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::{io, process};

use mdreader::association::{register, unregister};
use winreg::{HKCU, RegKey};

const SCRATCH: &str = r"Software\MDreaderTest";
const EXE: &str = r"C:\Años & cosas\100% notes\mdreader.exe";

/// One test at a time, because the last step of each deletes the key they share.
static LOCK: Mutex<()> = Mutex::new(());

/// Deleted when the test ends, also if it fails.
struct Scratch {
    root: RegKey,
    path: String,
    _lock: MutexGuard<'static, ()>,
}

impl Scratch {
    /// Holds what other programs may have written before.
    fn new(name: &str) -> Self {
        let lock = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        let path = format!(r"{SCRATCH}\{name}-{}", process::id());
        let (root, _) = HKCU.create_subkey(&path).expect("scratch key");
        let scratch = Self {
            root,
            path,
            _lock: lock,
        };
        scratch.write(r"Software\Classes\.md", "", "md");
        scratch.write(r"Software\Classes\.md\OpenWithProgids", "VSCode.md", "");
        scratch.write(r"Software\Classes\md\shell\open\command", "", "MDHero");
        scratch.write(r"Software\RegisteredApplications", "Other", "x");
        scratch
    }

    fn write(&self, key: &str, name: &str, value: &str) {
        let (key, _) = self.root.create_subkey(key).expect("key");
        key.set_value(name, &value).expect("value");
    }

    fn content(&self) -> Content {
        let mut content = Content::new();
        read(&self.root, "", &mut content).expect("readable scratch key");
        content
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = HKCU.delete_subkey_all(&self.path);
        // Fails if another test run still has its own key in here.
        let _ = HKCU.delete_subkey(SCRATCH);
    }
}

/// Every key, with an empty name, and every value, as `key|name`.
type Content = BTreeMap<String, String>;

fn read(key: &RegKey, path: &str, content: &mut Content) -> io::Result<()> {
    content.insert(path.to_owned(), String::new());
    for value in key.enum_values() {
        let (name, _) = value?;
        content.insert(format!("{path}|{name}"), key.get_value(&name)?);
    }
    for name in key.enum_keys() {
        let name = name?;
        read(
            &key.open_subkey(&name)?,
            &format!(r"{path}\{name}"),
            content,
        )?;
    }
    Ok(())
}

fn added(before: &Content, after: &Content) -> Vec<(String, String)> {
    for (name, value) in before {
        assert_eq!(after.get(name), Some(value), "{name} was changed");
    }
    after
        .iter()
        .filter(|(name, _)| !before.contains_key(*name))
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

fn owned(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut entries: Vec<_> = entries
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    entries.sort();
    entries
}

/// Keys for all programs that did not exist before. They stay, empty.
const SHARED: [(&str, &str); 2] = [
    (r"\Software\Classes\.mdx", ""),
    (r"\Software\Classes\.mdx\OpenWithProgids", ""),
];

#[test]
fn register_writes_only_the_documented_entries() {
    let scratch = Scratch::new("register");
    let before = scratch.content();
    register(&scratch.root, Path::new(EXE)).expect("registered");

    let icon = format!("\"{EXE}\",0");
    let command = format!("\"{EXE}\" \"%1\"");
    let mut expected = vec![
        (r"\Software\Classes\.md\OpenWithProgids|MDreader.md", ""),
        (r"\Software\Classes\.mdx\OpenWithProgids|MDreader.mdx", ""),
        (r"\Software\Classes\MDreader.md", ""),
        (r"\Software\Classes\MDreader.md|", "Markdown Document"),
        (r"\Software\Classes\MDreader.md\DefaultIcon", ""),
        (r"\Software\Classes\MDreader.md\DefaultIcon|", &icon),
        (r"\Software\Classes\MDreader.md\shell", ""),
        (r"\Software\Classes\MDreader.md\shell\open", ""),
        (r"\Software\Classes\MDreader.md\shell\open\command", ""),
        (
            r"\Software\Classes\MDreader.md\shell\open\command|",
            &command,
        ),
        (r"\Software\Classes\MDreader.mdx", ""),
        (r"\Software\Classes\MDreader.mdx|", "MDX Document"),
        (r"\Software\Classes\MDreader.mdx\DefaultIcon", ""),
        (r"\Software\Classes\MDreader.mdx\DefaultIcon|", &icon),
        (r"\Software\Classes\MDreader.mdx\shell", ""),
        (r"\Software\Classes\MDreader.mdx\shell\open", ""),
        (r"\Software\Classes\MDreader.mdx\shell\open\command", ""),
        (
            r"\Software\Classes\MDreader.mdx\shell\open\command|",
            &command,
        ),
        (r"\Software\MDreader", ""),
        (r"\Software\MDreader\Capabilities", ""),
        (
            r"\Software\MDreader\Capabilities|ApplicationName",
            "MDreader",
        ),
        (
            r"\Software\MDreader\Capabilities|ApplicationDescription",
            "Lightweight read-only Markdown viewer",
        ),
        (r"\Software\MDreader\Capabilities\FileAssociations", ""),
        (
            r"\Software\MDreader\Capabilities\FileAssociations|.md",
            "MDreader.md",
        ),
        (
            r"\Software\MDreader\Capabilities\FileAssociations|.mdx",
            "MDreader.mdx",
        ),
        (
            r"\Software\RegisteredApplications|MDreader",
            r"Software\MDreader\Capabilities",
        ),
    ];
    expected.extend(SHARED);
    assert_eq!(added(&before, &scratch.content()), owned(&expected));
}

#[test]
fn registering_again_only_updates_the_program_path() {
    let scratch = Scratch::new("again");
    register(&scratch.root, Path::new(r"C:\old\mdreader.exe")).expect("registered");
    register(&scratch.root, Path::new(EXE)).expect("registered again");
    let twice = scratch.content();
    unregister(&scratch.root).expect("unregistered");
    register(&scratch.root, Path::new(EXE)).expect("registered");
    assert_eq!(twice, scratch.content());
}

#[test]
fn unregister_removes_every_entry_and_nothing_else() {
    let scratch = Scratch::new("unregister");
    let before = scratch.content();
    register(&scratch.root, Path::new(EXE)).expect("registered");
    unregister(&scratch.root).expect("unregistered");
    assert_eq!(added(&before, &scratch.content()), owned(&SHARED));
}

#[test]
fn unregister_keeps_unknown_settings_of_the_program() {
    let scratch = Scratch::new("settings");
    scratch.write(r"Software\MDreader", "Unknown", "x");
    let before = scratch.content();
    register(&scratch.root, Path::new(EXE)).expect("registered");
    unregister(&scratch.root).expect("unregistered");
    assert_eq!(added(&before, &scratch.content()), owned(&SHARED));
}

#[test]
fn a_half_finished_registration_can_be_removed_or_completed() {
    let scratch = Scratch::new("half");
    let before = scratch.content();
    let stop_halfway = || {
        scratch.write(r"Software\Classes\MDreader.md", "", "Markdown Document");
        scratch.write(r"Software\Classes\MDreader.md\DefaultIcon", "", "old");
        scratch.write(r"Software\MDreader\Capabilities", "ApplicationName", "x");
    };
    stop_halfway();
    unregister(&scratch.root).expect("unregistered");
    assert_eq!(before, scratch.content());

    register(&scratch.root, Path::new(EXE)).expect("registered");
    let complete = scratch.content();
    unregister(&scratch.root).expect("unregistered");
    stop_halfway();
    register(&scratch.root, Path::new(EXE)).expect("completed");
    assert_eq!(complete, scratch.content());
}

#[test]
fn unregister_does_nothing_when_not_registered() {
    let scratch = Scratch::new("nothing");
    let before = scratch.content();
    unregister(&scratch.root).expect("nothing to do");
    assert_eq!(before, scratch.content());
}
