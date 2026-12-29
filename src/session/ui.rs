//! What the session needs from the window. A trait, so the tests can stand in for the user
//! and for a slow page.

use std::path::{Path, PathBuf};

use crate::document::{EditError, Question, SaveError};
use crate::view::editor;

/// What to do with unsaved text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Save,
    Discard,
    Cancel,
}

pub trait Ui {
    /// Loads the page at this path and query. Until it is there the old one stays.
    fn load(&self, address: &str);
    /// The answer goes to `Session::answered` later, or never.
    fn read_editor(&self, question: &editor::Question);
    fn show_state(&self, path: Option<&Path>, is_dirty: bool);
    /// The page stays as it is, but reading the file again does not lose text any more.
    fn text_is_saved(&self);

    fn pick_file(&self, current: Option<&Path>) -> Option<PathBuf>;
    fn pick_copy(&self, current: &Path) -> Option<PathBuf>;
    fn ask_to_save(&self, path: &Path) -> Choice;
    fn ask_to_continue(&self, question: &Question) -> bool;
    /// Returns whether to save a copy, if that could help.
    fn show_save_error(&self, error: &SaveError) -> bool;
    /// Whether to go on waiting for the latest text, instead of using the last one known.
    fn ask_to_wait(&self, path: &Path) -> bool;
    fn show_edit_error(&self, error: &EditError);
    fn show_crash(&self);
}
