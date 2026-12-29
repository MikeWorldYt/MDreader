//! What is left when saving fails or the page crashes.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;

use mdreader::session::{Action, Choice, Next};

use crate::fake::Window;

#[test]
fn a_failed_save_does_not_close_the_window() {
    let mut window = Window::editing("failed");
    window.type_text(" new");
    let copy = window.folder.join("copy.md");
    // Others may read the file, but not replace it.
    let lock = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&window.file);
    for (wants_copy, pick, next) in [
        (false, None, Next::Continue),
        (true, Some(None), Next::Continue),
        (true, Some(Some(copy.clone())), Next::Exit),
    ] {
        window.state_mut().choices.push_back(Choice::Save);
        window.state_mut().agrees.push_back(wants_copy);
        window.state_mut().picks.extend(pick);
        assert_eq!(window.request(Action::Close), Next::Continue);
        assert_eq!(window.reply(), next);
        assert_eq!(window.on_disk(), "old");
    }
    drop(lock);
    assert_eq!(fs::read_to_string(&copy).expect("copy exists"), "old new");
}

#[test]
fn after_saving_a_copy_the_window_shows_the_copy() {
    let mut window = Window::editing("copy");
    window.type_text(" new");
    let copy = window.folder.join("copy.md");
    let lock = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&window.file);
    window.state_mut().agrees.push_back(true);
    window.state_mut().picks.push_back(Some(copy.clone()));
    assert_eq!(window.request(Action::Save), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    drop(lock);
    assert_eq!(window.state().title.as_ref(), Some(&copy));
    assert!(!window.state().is_dirty);
    window.type_text("er");
    assert_eq!(window.request(Action::Save), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert_eq!(fs::read_to_string(&copy).expect("copy exists"), "old newer");
    assert_eq!(window.on_disk(), "old");
}

#[test]
fn after_a_crash_the_editor_starts_again_with_the_text() {
    let mut window = Window::editing("crash");
    window.type_text(" new");
    assert_eq!(window.pass(500), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert_eq!(window.request(Action::Close), Next::Continue);
    window.session.page_crashed();
    assert_eq!(window.dialogs(), ["crash"]);
    window.finish_load();
    assert_eq!(window.state().text.as_deref(), Some("old new"));
    // The action from before the crash is forgotten.
    assert_eq!(window.pass(500), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert!(window.type_text("er") && window.state().is_dirty);
}

#[test]
fn a_crash_of_the_view_changes_nothing() {
    let mut window = Window::new("crash-view");
    window.session.page_crashed();
    assert_eq!(window.dialogs(), [""; 0]);
}
