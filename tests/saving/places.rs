//! Saving in places that make it hard: links, long names, closed folders, private files.

use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

use mdreader::document::{Question, SaveError};

use crate::folder::{Folder, asked, open};

const HIDDEN: u32 = 2;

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
}

/// The third name is as long as Windows allows.
#[test]
fn the_name_of_the_file_does_not_matter() {
    let folder = Folder::new("names");
    for name in [
        "a b & ñ 😀.md",
        ".mdr.tmp",
        &format!("{}.md", "n".repeat(252)),
    ] {
        let path = folder.0.join(name);
        // Without the prefix of real paths, the whole path has a limit too.
        let path = fs::canonicalize(&folder.0)
            .expect("folder exists")
            .join(path.file_name().expect("has a name"));
        fs::write(&path, "old").expect("file is written");
        let mut draft = open(&path);
        draft.set_text("new".to_owned());
        draft.save(&[]).expect("file is saved");
        assert_eq!(fs::read(&path).expect("file is readable"), b"new", "{name}");
    }
    assert_eq!(folder.names().len(), 3);
}

fn icacls(path: &Path, change: &[&str]) {
    let done = Command::new("icacls").arg(path).args(change).output();
    assert!(done.is_ok_and(|done| done.status.success()), "{change:?}");
}

#[test]
fn a_copy_can_be_saved_when_the_folder_takes_no_new_files() {
    let folder = Folder::new("no-create");
    let inside = folder.0.join("closed");
    fs::create_dir(&inside).expect("folder is created");
    let path = inside.join("a.md");
    fs::write(&path, "old").expect("file is written");
    let user = std::env::var("USERNAME").expect("the user has a name");
    let mut draft = open(&path);
    draft.set_text("new".to_owned());
    // Only creating files is denied, for the folder itself.
    icacls(&inside, &["/deny", &format!("{user}:(WD)")]);
    let error = draft.save(&[]);
    let copy = folder.0.join("copy.md");
    let copied = draft.save_as(&copy, &[]);
    icacls(&inside, &["/remove:d", &user]);

    let error = error.expect_err("the folder takes no new files");
    assert!(error.is_about_the_place(), "{error}");
    assert!(
        error.to_string().contains("create files in its folder"),
        "{error}"
    );
    assert_eq!(fs::read(&path).expect("file is readable"), b"old");
    copied.expect("copy is saved");
    assert_eq!(fs::read(&copy).expect("copy is readable"), b"new");
    assert_eq!(draft.path(), copy);
    assert!(!draft.is_dirty());
}

#[test]
fn a_private_file_stays_private() {
    let folder = Folder::new("private");
    let path = folder.file("a.md", b"old");
    let user = std::env::var("USERNAME").expect("the user has a name");
    icacls(&path, &["/inheritance:r", "/grant:r", &format!("{user}:F")]);
    let permissions = || {
        let output = Command::new("icacls")
            .arg(&path)
            .output()
            .expect("icacls runs");
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let before = permissions();
    let mut draft = open(&path);
    draft.set_text("new".to_owned());
    draft.save(&[]).expect("file is saved");
    assert_eq!(permissions(), before);
}

/// Links need a right that not every user has. Returns whether the test can go on.
fn link(target: &Path, link: &Path) -> bool {
    let _ = fs::remove_file(link);
    let made = std::os::windows::fs::symlink_file(target, link).is_ok();
    if !made {
        eprintln!("not tested: this user may not create links");
    }
    made
}

#[test]
fn saving_through_a_link_changes_the_file_behind_it() {
    let folder = Folder::new("links");
    let (path, other) = (folder.file("a.md", b"old"), folder.file("b.md", b"other"));
    let name = folder.0.join("link.md");
    if !link(&path, &name) {
        return;
    }
    let mut draft = open(&name);
    draft.set_text("new".to_owned());
    draft.save(&[]).expect("file is saved");
    assert_eq!(fs::read(&path).expect("file is readable"), b"new");

    // The file behind it is deleted.
    fs::remove_file(&path).expect("file is removed");
    assert_eq!(asked(draft.save(&[])), Some(Question::Deleted));
    draft.save(&[Question::Deleted]).expect("file is saved");
    assert_eq!(fs::read(&path).expect("file is readable"), b"new");
    let is_link = || fs::symlink_metadata(&name).is_ok_and(|link| link.is_symlink());
    assert!(is_link());

    // The link leads to another file now.
    assert!(link(&other, &name));
    draft.set_text("newer".to_owned());
    let error = draft.save(&[]).expect_err("this is another file");
    assert!(matches!(error, SaveError::Moved(_)) && error.to_string().contains("b.md"));
    assert_eq!(fs::read(&other).expect("file is readable"), b"other");
    assert_eq!(fs::read(&path).expect("file is readable"), b"new");
}
