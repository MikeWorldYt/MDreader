//! Saves the text, asks the user whatever that takes, and asks before text is lost.

use std::path::PathBuf;

use super::{Choice, Session, Ui};
use crate::content::Content;
use crate::document::SaveError;

impl<U: Ui> Session<U> {
    pub(super) fn may_discard(&mut self, is_latest: bool) -> bool {
        let Some(draft) = &self.draft else {
            return true;
        };
        if is_latest && !draft.is_dirty() {
            return true;
        }
        match self.ui.ask_to_save(draft.path()) {
            Choice::Save => self.save(),
            // Nothing is thrown away yet: the file picker may still be cancelled.
            Choice::Discard => true,
            Choice::Cancel => false,
        }
    }

    /// Returns whether a file now has the text.
    pub(super) fn save(&mut self) -> bool {
        let Some(draft) = &mut self.draft else {
            return true;
        };
        let mut agreed = Vec::new();
        let mut copy: Option<PathBuf> = None;
        loop {
            let result = match &copy {
                Some(path) => draft.save_as(path, &agreed),
                None => draft.save(&agreed),
            };
            match result {
                Ok(()) => break,
                Err(SaveError::Ask(question)) => {
                    if !self.ui.ask_to_continue(&question) {
                        return false;
                    }
                    agreed.push(question);
                }
                Err(error) => {
                    if !self.ui.show_save_error(&error) {
                        return false;
                    }
                    copy = self.ui.pick_copy(draft.path());
                    if copy.is_none() {
                        return false;
                    }
                }
            }
        }
        self.text_is_saved(copy.is_some());
        true
    }

    fn text_is_saved(&mut self, is_moved: bool) {
        if self.is_editing {
            if let Some(draft) = self.draft.as_ref().filter(|_| is_moved) {
                // The page stays, so it keeps its number.
                let content = Content::Editor(draft.document(), self.editor_pages);
                self.current.set(content);
            }
        } else if let Some(draft) = self.draft.take() {
            // From now on the view shows the file again.
            self.current.set(Content::File(draft.path().to_owned()));
            self.ui.text_is_saved();
        }
        self.show_state();
    }
}
