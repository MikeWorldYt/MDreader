//! The file of this window and its unsaved text. Everything that could lose text asks first.
//! Nothing about opened files is written to disk.

mod pages;
mod requests;
mod saving;
mod ui;

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::content::Current;
use crate::document::Draft;
use crate::view::editor::{Place, Question, Reading};
pub use requests::Action;
use requests::Requests;
pub use ui::{Choice, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Next {
    Continue,
    Exit,
}

pub struct Session<U> {
    ui: U,
    current: Current,
    /// Kept while the text is edited, and in the view as long as it is not saved.
    draft: Option<Draft>,
    is_editing: bool,
    editor_pages: u64,
    /// Where the editor of this file was, for the next time it is shown.
    place: Place,
    requests: Requests,
}

impl<U: Ui> Session<U> {
    pub fn new(ui: U, current: Current) -> Self {
        Self {
            ui,
            current,
            draft: None,
            is_editing: false,
            editor_pages: 0,
            place: Place::default(),
            requests: Requests::default(),
        }
    }

    pub fn ui(&self) -> &U {
        &self.ui
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.current.get().path().map(Path::to_owned)
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.requests.wake_at()
    }

    pub fn page_loaded(&mut self, now: Instant) {
        if self.is_editing {
            self.requests.start(now);
        }
    }

    /// Runs the action, in the editor as soon as the latest text is known.
    pub fn request(&mut self, action: Action, now: Instant) -> Next {
        if !self.is_editing {
            return self.run(action, true);
        }
        self.requests.wait(action, now);
        self.ask();
        Next::Continue
    }

    pub fn answered(&mut self, question: u64, reading: Reading) -> Next {
        if !self.requests.accept(question) {
            return Next::Continue;
        }
        match reading {
            Reading::Editor(place, text) => {
                self.place = place;
                if let (Some(draft), Some(text)) = (&mut self.draft, text) {
                    draft.set_text(text);
                    self.requests.set_received(question);
                    self.show_state();
                }
            }
            // Nobody can have typed in a page that was never read, so the text is complete.
            Reading::Unavailable if self.requests.received() == 0 => {}
            // The actions go on waiting for one of the next questions.
            Reading::Unavailable => return Next::Continue,
        }
        let actions = self.requests.take(question);
        self.run_all(&actions, true)
    }

    pub fn wake(&mut self, now: Instant) -> Next {
        if self.requests.is_due(now) {
            self.ask();
        }
        if !self.requests.is_overdue(now) {
            return Next::Continue;
        }
        let path = self.path().unwrap_or_default();
        if self.ui.ask_to_wait(&path) {
            self.requests.wait_longer(Instant::now());
            return Next::Continue;
        }
        let actions = self.requests.take(u64::MAX);
        self.run_all(&actions, false)
    }

    /// Starts the editor again with the last text known. The dialog keeps a text that always
    /// ends in a crash from doing so without pause.
    pub fn page_crashed(&mut self) {
        if self.is_editing {
            self.ui.show_crash();
            self.show_editor();
        }
    }

    fn ask(&mut self) {
        let question = Question {
            address: self.current.get().address(),
            number: self.requests.ask(),
            received: self.requests.received(),
            is_locked: self.requests.is_leaving(),
            place: self.place,
        };
        self.ui.read_editor(&question);
    }

    fn run_all(&mut self, actions: &[Action], is_latest: bool) -> Next {
        let page = self.editor_pages;
        for action in actions {
            if self.run(*action, is_latest) == Next::Exit {
                return Next::Exit;
            }
        }
        let was_locked = actions.iter().any(|action| action.leaves_editor());
        if was_locked && self.is_editing && self.editor_pages == page {
            // The user stays after all. The next question unlocks the text box.
            self.ask();
        }
        Next::Continue
    }

    /// `is_latest` is false when the editor may have text that never arrived.
    fn run(&mut self, action: Action, is_latest: bool) -> Next {
        match action {
            Action::Save => {
                self.save();
            }
            Action::View => self.stop_editing(),
            Action::Open => {
                if self.may_discard(is_latest)
                    && let Some(path) = self.ui.pick_file(self.path().as_deref())
                {
                    self.place = Place::default();
                    self.show_file(path);
                }
            }
            Action::Reload => {
                if self.may_discard(is_latest) {
                    self.reload();
                }
            }
            Action::Close => {
                if self.may_discard(is_latest) {
                    return Next::Exit;
                }
            }
        }
        Next::Continue
    }
}
