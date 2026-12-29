//! Native dialogs: the file picker and the messages that no page can show.

use std::error::Error;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use tao::window::Window;

use crate::document::{EditError, Question, SaveError};
use crate::session::Choice;

pub const REGISTERED: &str = "MDreader is now in the \"Open with\" list of .md and .mdx files.

To make it the default program, do this once for each of the two types:
right click a file > Open with > Choose another app > MDreader, \
tick \"Always use this app\" and press OK.

If you move mdreader.exe, run it again with --register.";

pub const UNREGISTERED: &str = "MDreader is no longer in the \"Open with\" list.

You can now delete mdreader.exe.";

const SETUP_UNFINISHED: &str = "MDreader could not finish changing the registry. \
Some of the changes may have been made.

Run the same command again to complete them.";

const CANNOT_SHOW: &str = "MDreader cannot show the document.";
const NO_WEBVIEW2: &str = "MDreader needs the Microsoft Edge WebView2 Runtime, \
which is not installed or cannot be used.

Install it from https://developer.microsoft.com/microsoft-edge/webview2/ and try again.";

const SAVE: &str = "Save";
const DISCARD: &str = "Don't save";
const CANCEL: &str = "Cancel";
const REPLACE: &str = "Replace";
const SAVE_COPY: &str = "Save a copy...";
const WAIT: &str = "Wait";
const USE_LAST: &str = "Use the last text known";

/// Starts in the folder of the current file, like Notepad.
pub fn pick_file(parent: &Window, current: Option<&Path>) -> Option<PathBuf> {
    let mut dialog = FileDialog::new()
        .set_parent(parent)
        .set_title("Open")
        .add_filter("Markdown files", &["md", "mdx"])
        .add_filter("All files", &["*"]);
    if let Some(folder) = current.and_then(Path::parent) {
        dialog = dialog.set_directory(folder);
    }
    dialog.pick_file()
}

/// Windows asks before an existing file is chosen.
pub fn pick_copy(parent: &Window, current: &Path) -> Option<PathBuf> {
    let part = |part: Option<&OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let extension = part(current.extension());
    let mut dialog = FileDialog::new()
        .set_parent(parent)
        .set_title("Save a copy")
        .set_file_name(format!("{} - copy.{extension}", part(current.file_stem())))
        .add_filter("Markdown files", &["md", "mdx"])
        .add_filter("All files", &["*"]);
    if let Some(folder) = current.parent() {
        dialog = dialog.set_directory(folder);
    }
    dialog.save_file()
}

pub fn show_error(parent: &Window, error: &dyn Error) {
    error_message(CANNOT_SHOW, error).set_parent(parent).show();
}

pub fn show_link_error(parent: &Window, error: &dyn Error) {
    error_message("This link cannot be opened.", error)
        .set_parent(parent)
        .show();
}

pub fn show_edit_error(parent: &Window, error: &EditError) {
    error_message("This file cannot be edited.", error)
        .set_parent(parent)
        .show();
}

/// Returns whether to save a copy.
pub fn show_save_error(parent: &Window, error: &SaveError) -> bool {
    let dialog = error_message("The file was not saved.", error);
    if error.is_about_the_place() {
        is_first(parent, dialog, SAVE_COPY, CANCEL)
    } else {
        dialog.set_parent(parent).show();
        false
    }
}

pub fn show_crash(parent: &Window) {
    let text = "The editor stopped working and starts again now.

Check the last words you typed, because they may be missing.";
    message(MessageLevel::Error, text).set_parent(parent).show();
}

/// Closing the dialog counts as "Cancel".
pub fn ask_to_save(parent: &Window, name: &str) -> Choice {
    let question = format!("Do you want to save the changes to {name}?");
    let buttons = MessageButtons::YesNoCancelCustom(SAVE.into(), DISCARD.into(), CANCEL.into());
    let answer = message(MessageLevel::Warning, &question)
        .set_buttons(buttons)
        .set_parent(parent)
        .show();
    match answer {
        MessageDialogResult::Custom(label) if label == SAVE => Choice::Save,
        MessageDialogResult::Custom(label) if label == DISCARD => Choice::Discard,
        _ => Choice::Cancel,
    }
}

pub fn ask_to_continue(parent: &Window, question: &Question) -> bool {
    let dialog = message(MessageLevel::Warning, &question.to_string());
    if *question == Question::ChangedOnDisk {
        // The first button is the default one, and this must not happen by accident.
        is_second(parent, dialog, CANCEL, REPLACE)
    } else {
        is_first(parent, dialog, SAVE, CANCEL)
    }
}

/// Closing the dialog counts as waiting.
pub fn ask_to_wait(parent: &Window, name: &str) -> bool {
    let text = format!(
        "The editor has not answered yet, so the latest changes to {name} are not known. \
         Nothing was saved or closed.

If you do not wait, the last words you typed may be lost."
    );
    let dialog = message(MessageLevel::Warning, &text);
    !is_second(parent, dialog, WAIT, USE_LAST)
}

fn is_first(parent: &Window, dialog: MessageDialog, first: &str, second: &str) -> bool {
    ask(parent, dialog, first, second) == MessageDialogResult::Custom(first.into())
}

fn is_second(parent: &Window, dialog: MessageDialog, first: &str, second: &str) -> bool {
    ask(parent, dialog, first, second) == MessageDialogResult::Custom(second.into())
}

fn ask(parent: &Window, dialog: MessageDialog, first: &str, second: &str) -> MessageDialogResult {
    let buttons = MessageButtons::OkCancelCustom(first.into(), second.into());
    dialog.set_buttons(buttons).set_parent(parent).show()
}

pub fn show_startup_error(error: &dyn Error) {
    // Only checked now, so that a normal start does not wait for it.
    if wry::webview_version().is_err() {
        error_message(NO_WEBVIEW2, error).show();
    } else {
        error_message(CANNOT_SHOW, error).show();
    }
}

pub fn show_setup_done(text: &str) {
    message(MessageLevel::Info, text).show();
}

pub fn show_setup_error(error: &dyn Error) {
    error_message(SETUP_UNFINISHED, error).show();
}

fn error_message(problem: &str, error: &dyn Error) -> MessageDialog {
    message(MessageLevel::Error, &format!("{problem}\n\n{error}"))
}

fn message(level: MessageLevel, text: &str) -> MessageDialog {
    MessageDialog::new()
        .set_level(level)
        .set_title("MDreader")
        .set_description(text)
}
