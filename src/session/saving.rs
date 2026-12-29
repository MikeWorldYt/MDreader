//! Saves a draft and asks the user whatever that takes.

use tao::window::Window;

use crate::dialog::{self, Choice};
use crate::document::{Draft, SaveError};

/// Returns whether the file now has the text.
pub fn save(window: &Window, draft: &mut Draft) -> bool {
    let mut agreed = Vec::new();
    while let Err(error) = draft.save(&agreed) {
        match error {
            SaveError::Ask(question) => {
                if !dialog::ask_to_continue(window, &question) {
                    return false;
                }
                agreed.push(question);
            }
            error => {
                dialog::show_save_error(window, &error);
                return false;
            }
        }
    }
    true
}

pub enum Decision {
    Saved,
    /// The text may be lost, but it is not lost yet.
    Discard,
    Stay,
}

pub fn ask(window: &Window, draft: &mut Draft) -> Decision {
    match dialog::ask_to_save(window, &draft.document().name()) {
        Choice::Save if save(window, draft) => Decision::Saved,
        Choice::Discard => Decision::Discard,
        Choice::Save | Choice::Cancel => Decision::Stay,
    }
}
