//! Moves the session between the document and the text box.

use std::path::PathBuf;
use std::time::Instant;

use super::{Action, Next, Session, Ui};
use crate::content::Content;
use crate::document::Draft;

impl<U: Ui> Session<U> {
    pub fn toggle(&mut self, now: Instant) -> Next {
        if self.is_editing {
            return self.request(Action::View, now);
        }
        if self.draft.is_some() || self.open_draft() {
            self.show_editor();
        }
        Next::Continue
    }

    /// Loads the current page, again if a click on the old one has stopped it.
    pub fn load(&self) {
        self.ui.load(&self.current.get().address());
    }

    fn open_draft(&mut self) -> bool {
        let Some(path) = self.path() else {
            return false;
        };
        match Draft::open(&path) {
            Ok(draft) => self.draft = Some(draft),
            Err(error) => {
                self.ui.show_edit_error(&error);
                return false;
            }
        }
        true
    }

    pub(super) fn show_editor(&mut self) {
        let Some(draft) = &self.draft else {
            return;
        };
        self.editor_pages += 1;
        let content = Content::Editor(draft.document(), self.editor_pages);
        self.show(content, true);
    }

    pub(super) fn stop_editing(&mut self) {
        let Some(draft) = self.draft.as_ref().filter(|_| self.is_editing) else {
            return;
        };
        if draft.is_dirty() {
            let content = Content::Unsaved(draft.document());
            self.show(content, false);
        } else {
            let path = draft.path().to_owned();
            self.show_file(path);
        }
    }

    pub(super) fn reload(&mut self) {
        if self.is_editing {
            if self.open_draft() {
                self.show_editor();
            }
        } else if let Some(path) = self.path() {
            self.show_file(path);
        }
    }

    pub(super) fn show_file(&mut self, path: PathBuf) {
        self.draft = None;
        self.show(Content::File(path), false);
    }

    fn show(&mut self, content: Content, is_editing: bool) {
        self.requests.stop();
        self.is_editing = is_editing;
        self.current.set(content);
        self.show_state();
        self.load();
    }

    pub(super) fn show_state(&self) {
        let is_dirty = self.draft.as_ref().is_some_and(Draft::is_dirty);
        self.ui.show_state(self.path().as_deref(), is_dirty);
    }
}
