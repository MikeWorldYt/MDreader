//! Unsaved text must survive slow pages, late answers, failed saves and every "Cancel".

mod failures;
mod fake;

use std::fs;

use fake::Window;
use mdreader::session::{Action, Choice, Next};
use mdreader::view::editor::{Place, Reading};

const LEAVING: [Action; 4] = [Action::View, Action::Open, Action::Reload, Action::Close];

#[test]
fn nothing_can_be_typed_while_another_page_loads() {
    let mut window = Window::editing("load");
    assert!(window.type_text(" new"));
    assert_eq!(window.request(Action::View), Next::Continue);
    // Typed after the key, but before the page has seen the question.
    assert!(window.type_text(" words"));
    assert_eq!(window.reply(), Next::Continue);
    assert!(!window.type_text(" lost"));
    assert_eq!(window.request(Action::Save), Next::Continue);
    assert_eq!(window.on_disk(), "old new words");
    assert!(!window.state().is_dirty);
    window.finish_load();
    assert_eq!(window.state().shown, "/");
}

#[test]
fn a_reload_of_the_editor_starts_with_the_file() {
    let mut window = Window::editing("reload");
    window.type_text(" new");
    window.state_mut().choices.push_back(Choice::Discard);
    assert_eq!(window.request(Action::Reload), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    // The old page is still there, and a regular question must not unlock it.
    assert_eq!(window.pass(500), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert!(!window.type_text(" lost"));
    window.finish_load();
    assert_eq!(window.pass(500), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert!(window.type_text("er"));
    assert_eq!(window.state().text.as_deref(), Some("older"));
}

#[test]
fn a_late_answer_holds_every_action_back() {
    for action in [
        Action::Save,
        Action::View,
        Action::Open,
        Action::Reload,
        Action::Close,
    ] {
        let mut window = Window::editing("late");
        window.type_text(" new");
        assert_eq!(window.request(action), Next::Continue);
        let (number, reading) = window.read();
        window.state_mut().agrees.push_back(true);
        assert_eq!(window.pass(5000), Next::Continue);
        assert_eq!(window.dialogs(), ["wait?"], "{action:?}");
        // Nothing has happened meanwhile, and the user is not asked again at once.
        assert_eq!(window.pass(5000), Next::Continue);
        assert_eq!(window.dialogs(), [""; 0]);
        assert_eq!(window.on_disk(), "old");
        assert!(window.state().loading.is_none());

        window.state_mut().choices.push_back(Choice::Save);
        window.state_mut().picks.push_back(None);
        let next = window.session.answered(number, reading);
        assert_eq!(next == Next::Exit, action == Action::Close, "{action:?}");
        let expected = if action == Action::View {
            "old"
        } else {
            "old new"
        };
        assert_eq!(window.on_disk(), expected, "{action:?}");
    }
}

#[test]
fn the_last_text_known_is_used_only_when_the_user_says_so() {
    let mut window = Window::editing("last-known");
    window.type_text(" known");
    assert_eq!(window.pass(500), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    window.type_text(" unknown");
    assert_eq!(window.request(Action::Close), Next::Continue);
    window.state_mut().agrees.push_back(false);
    window.state_mut().choices.push_back(Choice::Save);
    assert_eq!(window.pass(5000), Next::Exit);
    assert_eq!(window.dialogs(), ["wait?", "save?"]);
    assert_eq!(window.on_disk(), "old known");
}

#[test]
fn saving_old_text_does_not_hide_the_newer_one() {
    let mut window = Window::editing("old-save");
    window.type_text(" new");
    assert_eq!(window.request(Action::Save), Next::Continue);
    window.state_mut().agrees.push_back(false);
    assert_eq!(window.pass(5000), Next::Continue);
    assert_eq!(window.on_disk(), "old");
    assert_eq!(window.reply(), Next::Continue);
    assert!(window.state().is_dirty);
}

#[test]
fn without_the_latest_text_closing_asks_even_if_nothing_seems_to_have_changed() {
    let mut window = Window::editing("unknown");
    window.type_text(" new");
    assert_eq!(window.request(Action::Close), Next::Continue);
    window.state_mut().agrees.push_back(false);
    window.state_mut().choices.push_back(Choice::Cancel);
    assert_eq!(window.pass(5000), Next::Continue);
    assert_eq!(window.dialogs(), ["wait?", "save?"]);
    assert_eq!(window.reply(), Next::Continue);
    assert!(window.type_text("er") && window.state().is_dirty);
}

#[test]
fn an_answer_that_gets_lost_is_asked_for_again() {
    let mut window = Window::editing("lost");
    window.type_text(" new");
    assert_eq!(window.pass(500), Next::Continue);
    let (number, _) = window.read();
    let lost = window.session.answered(number, Reading::Unavailable);
    assert_eq!(lost, Next::Continue);
    assert_eq!(window.request(Action::Save), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert_eq!(window.on_disk(), "old new");
}

#[test]
fn an_action_waits_when_its_own_answer_gets_lost() {
    let mut window = Window::editing("lost-close");
    window.type_text(" new");
    assert_eq!(window.request(Action::Close), Next::Continue);
    let (number, _) = window.read();
    let lost = window.session.answered(number, Reading::Unavailable);
    assert_eq!(lost, Next::Continue);
    assert_eq!(window.dialogs(), [""; 0]);
    window.state_mut().choices.push_back(Choice::Save);
    assert_eq!(window.pass(500), Next::Continue);
    assert_eq!(window.reply(), Next::Exit);
    assert_eq!(window.on_disk(), "old new");
}

#[test]
fn cancel_keeps_the_text_and_unlocks_the_box() {
    for action in LEAVING.into_iter().filter(|action| *action != Action::View) {
        let mut window = Window::editing("cancel");
        window.type_text(" new");
        window.state_mut().choices.push_back(Choice::Cancel);
        assert_eq!(window.request(action), Next::Continue);
        assert_eq!(window.reply(), Next::Continue);
        assert_eq!(window.dialogs(), ["save?"], "{action:?}");
        assert!(window.state().loading.is_none());
        assert!(window.type_text("er"), "{action:?}");
        assert_eq!(window.on_disk(), "old");
    }
}

#[test]
fn cancel_in_the_file_picker_keeps_the_text() {
    let mut window = Window::editing("picker");
    window.type_text(" new");
    window.state_mut().choices.push_back(Choice::Discard);
    window.state_mut().picks.push_back(None);
    assert_eq!(window.request(Action::Open), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    assert_eq!(window.dialogs(), ["save?", "open"]);
    assert!(window.state().is_dirty && window.type_text("er"));
}

#[test]
fn cancel_at_a_question_of_the_save_keeps_the_window_open() {
    let mut window = Window::editing("question");
    window.type_text(" new");
    fs::write(&window.file, "theirs").expect("file is written");
    for (agrees, next, content) in [
        (false, Next::Continue, "theirs"),
        (true, Next::Exit, "old new"),
    ] {
        window.state_mut().choices.push_back(Choice::Save);
        window.state_mut().agrees.push_back(agrees);
        assert_eq!(window.request(Action::Close), Next::Continue);
        assert_eq!(window.reply(), next);
        assert_eq!(window.dialogs(), ["save?", "ChangedOnDisk"]);
        assert_eq!(window.on_disk(), content);
    }
}

#[test]
fn the_editor_opens_where_it_was() {
    let mut window = Window::editing("place");
    let place = Place {
        start: 2,
        end: 3,
        scroll: 40,
    };
    window.state_mut().place = place;
    assert_eq!(window.request(Action::View), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    window.finish_load();
    window.edit();
    assert_eq!(window.state().place, place);
}

#[test]
fn unsaved_text_in_the_view_is_asked_about_and_can_be_edited_again() {
    let mut window = Window::editing("view");
    window.type_text(" new");
    assert_eq!(window.request(Action::View), Next::Continue);
    assert_eq!(window.reply(), Next::Continue);
    window.finish_load();
    for action in [Action::Close, Action::Open, Action::Reload] {
        window.state_mut().choices.push_back(Choice::Cancel);
        assert_eq!(window.request(action), Next::Continue);
        assert_eq!(window.dialogs(), ["save?"], "{action:?}");
    }
    window.edit();
    assert_eq!(window.state().text.as_deref(), Some("old new"));
    assert_eq!(window.on_disk(), "old");
}

#[test]
fn files_that_cannot_be_edited_stay_in_the_view() {
    let mut window = Window::new("refused");
    fs::write(&window.file, b"MZ\0").expect("file is written");
    assert_eq!(window.session.toggle(window.now), Next::Continue);
    assert_eq!(window.dialogs(), ["not editable"]);
    assert!(window.state().loading.is_none());
}
