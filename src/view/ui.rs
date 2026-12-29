//! Gives the session the real window and the real dialogs.

use std::path::{Path, PathBuf};

use super::{Shown, View, editor};
use crate::app::{AppEvent, window_title};
use crate::dialog;
use crate::document::{EditError, Question, SaveError, display_name};
use crate::session::{Choice, Ui};

impl Ui for View {
    fn load(&self, address: &str) {
        if let Err(error) = self.navigate(address) {
            dialog::show_error(&self.window, &error);
        }
    }

    fn read_editor(&self, question: &editor::Question) {
        let proxy = self.proxy.clone();
        let number = question.number;
        let answer = move |result: String| {
            let _ = proxy.send_event(AppEvent::EditorText(number, editor::parse(&result)));
        };
        // Without an answer the session asks the user what to do.
        let _ = self
            .webview
            .evaluate_script_with_callback(&question.script(super::ORIGIN), answer);
    }

    fn show_state(&self, path: Option<&Path>, is_dirty: bool) {
        self.shutdown.block(is_dirty);
        self.window.set_title(&window_title(path, is_dirty));
    }

    fn text_is_saved(&self) {
        if self.shown.get() == Shown::Unsaved {
            self.shown.set(Shown::Document);
        }
    }

    fn pick_file(&self, current: Option<&Path>) -> Option<PathBuf> {
        dialog::pick_file(&self.window, current)
    }

    fn pick_copy(&self, current: &Path) -> Option<PathBuf> {
        dialog::pick_copy(&self.window, current)
    }

    fn ask_to_save(&self, path: &Path) -> Choice {
        dialog::ask_to_save(&self.window, &display_name(path))
    }

    fn ask_to_continue(&self, question: &Question) -> bool {
        dialog::ask_to_continue(&self.window, question)
    }

    fn show_save_error(&self, error: &SaveError) -> bool {
        dialog::show_save_error(&self.window, error)
    }

    fn ask_to_wait(&self, path: &Path) -> bool {
        dialog::ask_to_wait(&self.window, &display_name(path))
    }

    fn show_edit_error(&self, error: &EditError) {
        dialog::show_edit_error(&self.window, error);
    }

    fn show_crash(&self) {
        dialog::show_crash(&self.window);
    }
}
