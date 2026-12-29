//! Native dialogs: the file picker and the messages that no page can show.

use std::error::Error;
use std::path::{Path, PathBuf};

use rfd::{FileDialog, MessageDialog, MessageLevel};
use tao::window::Window;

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

pub fn show_error(parent: &Window, error: &dyn Error) {
    error_message(CANNOT_SHOW, error).set_parent(parent).show();
}

pub fn show_link_error(parent: &Window, error: &dyn Error) {
    error_message("This link cannot be opened.", error)
        .set_parent(parent)
        .show();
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
