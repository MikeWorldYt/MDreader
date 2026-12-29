//! Native dialogs: the file picker and error messages for problems the page cannot show.

use std::error::Error;
use std::path::{Path, PathBuf};

use rfd::{FileDialog, MessageDialog, MessageLevel};
use tao::window::Window;

const CANNOT_SHOW: &str = "MDreader cannot show the document.";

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
    error_message(CANNOT_SHOW, error).show();
}

fn error_message(problem: &str, error: &dyn Error) -> MessageDialog {
    MessageDialog::new()
        .set_level(MessageLevel::Error)
        .set_title("MDreader")
        .set_description(format!("{problem}\n\n{error}"))
}
