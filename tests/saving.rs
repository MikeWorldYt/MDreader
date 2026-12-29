//! Opening a file for editing and writing it back: nothing the user did not edit may change.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use mdreader::document::{Draft, EditError, LoadError, Question, SaveError, load};

const HIDDEN: u32 = 2;

/// A folder of its own for each test, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("saving-{name}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("folder is created");
        Self(path)
    }

    fn file(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, content).expect("file is written");
        path
    }

    fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).expect("folder is readable");
        let mut names: Vec<_> = entries
            .map(|entry| entry.expect("entry is readable").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn open(path: &Path) -> Draft {
    Draft::open(path).expect("file can be edited")
}

fn replace_text(draft: &mut Draft, old: &str, new: &str) {
    let text = draft.text().replace(old, new);
    draft.set_text(text);
}

fn asked(result: Result<(), SaveError>) -> Option<Question> {
    match result {
        Err(SaveError::Ask(question)) => Some(question),
        _ => None,
    }
}

fn utf16(text: &str, to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    text.encode_utf16().flat_map(to_bytes).collect()
}

#[test]
fn every_encoding_and_line_ending_survives_an_edit() {
    let folder = Folder::new("formats");
    for ending in ["\r\n", "\n", "\r"] {
        let before = format!("# Café{ending}{ending}old “text” €{ending}");
        let after = before.replace("old", "new ñ");
        let (latin, _, _) = encoding_rs::WINDOWS_1252.encode(&before);
        let (latin_after, _, _) = encoding_rs::WINDOWS_1252.encode(&after);
        let marked = |text: &str| format!("\u{feff}{text}");
        for (name, old, new) in [
            (
                "utf8",
                before.clone().into_bytes(),
                after.clone().into_bytes(),
            ),
            (
                "bom",
                marked(&before).into_bytes(),
                marked(&after).into_bytes(),
            ),
            (
                "utf16le",
                utf16(&marked(&before), u16::to_le_bytes),
                utf16(&marked(&after), u16::to_le_bytes),
            ),
            (
                "utf16be",
                utf16(&marked(&before), u16::to_be_bytes),
                utf16(&marked(&after), u16::to_be_bytes),
            ),
            ("latin", latin.to_vec(), latin_after.to_vec()),
        ] {
            let path = folder.file("a.md", &old);
            let mut draft = open(&path);
            assert_eq!(draft.text(), "# Café\n\nold “text” €\n", "{name}");
            assert!(!draft.is_dirty());
            draft.save(&[]).expect("nothing to write");
            assert_eq!(fs::read(&path).ok(), Some(old), "{name} {ending:?}");

            replace_text(&mut draft, "old", "new ñ");
            assert!(draft.is_dirty());
            draft.save(&[]).expect("file is saved");
            assert!(!draft.is_dirty());
            assert_eq!(fs::read(&path).ok(), Some(new), "{name} {ending:?}");
        }
    }
    assert_eq!(folder.names(), ["a.md"]);
}

#[test]
fn text_is_unsaved_only_while_it_differs() {
    let folder = Folder::new("dirty");
    let mut draft = open(&folder.file("a.md", b"one\r\n"));
    draft.set_text("two\n".to_owned());
    assert!(draft.is_dirty());
    assert_eq!(draft.document().text(), "two\n");
    draft.set_text("one\n".to_owned());
    assert!(!draft.is_dirty());
}

#[test]
fn files_that_would_be_damaged_are_not_edited() {
    let folder = Folder::new("refused");
    let too_large = "a".repeat(2 * 1024 * 1024 + 1);
    let nul = utf16("\u{feff}a\0b", u16::to_le_bytes);
    for (content, reason) in [
        (b"\xEF\xBB\xBFa\xE9".as_slice(), EditError::Damaged),
        (b"\xFF\xFEa\0\0", EditError::Damaged),
        (b"\xFF\xFE\0\xD8a\0", EditError::Damaged),
        (b"MZ\0", EditError::Load(LoadError::NotText)),
        (&nul, EditError::NotEditable),
        (too_large.as_bytes(), EditError::TooLarge),
    ] {
        let path = folder.file("a.md", content);
        assert_eq!(Draft::open(&path).err(), Some(reason));
        assert_eq!(fs::read(&path).expect("file is readable"), content);
    }
    assert_eq!(
        Draft::open(&folder.0.join("missing.md")).err(),
        Some(EditError::Load(LoadError::NotFound))
    );
}

#[test]
fn read_only_files_are_never_written() {
    let folder = Folder::new("read-only");
    let path = folder.file("a.md", b"old");
    let mut draft = open(&path);
    let set_read_only = |value| {
        let mut permissions = fs::metadata(&path).expect("file exists").permissions();
        permissions.set_readonly(value);
        fs::set_permissions(&path, permissions).expect("attribute is set");
    };
    set_read_only(true);
    let refused = Draft::open(&path).err();
    draft.set_text("new".to_owned());
    let result = draft.save(&[]);
    let content = fs::read(&path).expect("file is readable");
    set_read_only(false);
    assert_eq!(refused, Some(EditError::ReadOnly));
    assert!(matches!(result, Err(SaveError::Write(_))));
    assert_eq!(content, b"old");
    assert!(draft.is_dirty());
    assert_eq!(folder.names(), ["a.md"]);
}

#[test]
fn files_in_use_are_left_alone() {
    let folder = Folder::new("in-use");
    let path = folder.file("a.md", b"old");
    let mut draft = open(&path);
    draft.set_text("new".to_owned());
    // Others may read it, but not replace it.
    let lock = OpenOptions::new().read(true).share_mode(1).open(&path);
    let error = draft.save(&[]).expect_err("the file is locked");
    assert!(error.to_string().contains("in use"), "{error}");
    assert_eq!(folder.names(), ["a.md"]);
    drop(lock);
    draft.save(&[]).expect("file is saved");
    assert_eq!(fs::read(&path).expect("file is readable"), b"new");
}

#[test]
fn changes_by_other_programs_are_not_replaced_without_asking() {
    let folder = Folder::new("changed");
    let path = folder.file("a.md", b"old");
    let mut draft = open(&path);
    draft.set_text("mine".to_owned());

    fs::write(&path, "theirs").expect("file is written");
    assert_eq!(asked(draft.save(&[])), Some(Question::ChangedOnDisk));
    assert_eq!(fs::read(&path).expect("file is readable"), b"theirs");
    draft
        .save(&[Question::ChangedOnDisk])
        .expect("file is saved");
    assert_eq!(fs::read(&path).expect("file is readable"), b"mine");
    draft.set_text("mine 2".to_owned());
    draft.save(&[]).expect("asks only once");

    fs::remove_file(&path).expect("file is removed");
    assert_eq!(asked(draft.save(&[])), Some(Question::Deleted));
    assert!(!path.exists());
    draft.save(&[Question::Deleted]).expect("file is saved");
    assert_eq!(fs::read(&path).expect("file is readable"), b"mine 2");
}

#[test]
fn mixed_line_endings_are_made_equal_only_after_asking() {
    let folder = Folder::new("mixed");
    let path = folder.file("a.md", b"a\r\nb\r\nc\n");
    let mut draft = open(&path);
    draft.save(&[]).expect("nothing to write");
    replace_text(&mut draft, "b", "B");
    let question = asked(draft.save(&[])).expect("asks");
    assert!(question.to_string().contains("CRLF"), "{question}");
    assert_eq!(fs::read(&path).expect("file is readable"), b"a\r\nb\r\nc\n");
    draft.save(&[question]).expect("file is saved");
    assert_eq!(
        fs::read(&path).expect("file is readable"),
        b"a\r\nB\r\nc\r\n"
    );
}

#[test]
fn the_encoding_changes_only_after_asking() {
    let folder = Folder::new("to-utf8");
    let path = folder.file("a.md", b"caf\xE9");
    let mut draft = open(&path);
    assert_eq!(draft.document().notices().len(), 1);
    draft.set_text("café 😀".to_owned());
    assert_eq!(asked(draft.save(&[])), Some(Question::ToUtf8));
    assert_eq!(fs::read(&path).expect("file is readable"), b"caf\xE9");
    draft.save(&[Question::ToUtf8]).expect("file is saved");
    assert_eq!(
        fs::read(&path).expect("file is readable"),
        "café 😀".as_bytes()
    );
    assert!(draft.document().notices().is_empty());

    // No encoding can hold this one in a file that opens again.
    draft.set_text("a\0".to_owned());
    assert!(matches!(draft.save(&[]), Err(SaveError::NotText)));
    assert_eq!(load(&path).expect("file opens").text(), "café 😀");
}

#[test]
fn saving_keeps_attributes_streams_and_links() {
    let folder = Folder::new("attributes");
    let path = folder.file("a.md", b"old");
    let stream = folder.0.join("a.md:note");
    fs::write(&stream, "kept").expect("the disk has streams");
    let created = fs::metadata(&path).expect("file exists").creation_time();
    let hide = Command::new("attrib").arg("+h").arg(&path).status();
    assert!(hide.is_ok_and(|status| status.success()));

    let mut draft = open(&path);
    draft.set_text("new".to_owned());
    draft.save(&[]).expect("file is saved");
    let after = fs::metadata(&path).expect("file exists");
    assert_eq!(fs::read(&path).expect("file is readable"), b"new");
    assert_eq!(after.creation_time(), created);
    assert_eq!(after.file_attributes() & HIDDEN, HIDDEN);
    assert_eq!(fs::read(&stream).expect("stream exists"), b"kept");

    // Creating links needs a right that not every user has.
    let link = folder.0.join("link.md");
    if std::os::windows::fs::symlink_file(&path, &link).is_ok() {
        let mut draft = open(&link);
        draft.set_text("through the link".to_owned());
        draft.save(&[]).expect("file is saved");
        assert!(fs::symlink_metadata(&link).is_ok_and(|link| link.is_symlink()));
        assert_eq!(fs::read(&path).expect("readable"), b"through the link");
    }
}
