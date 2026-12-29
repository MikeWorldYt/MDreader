//! The file of this window and its unsaved text. Everything that could lose text asks first.
//! Nothing about opened files is written to disk.

mod requests;
mod saving;

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::app::window_title;
use crate::content::{Content, Current};
use crate::dialog;
use crate::document::Draft;
use crate::view::View;
use crate::view::editor::Reading;
pub use requests::Action;
use requests::Requests;
use saving::Decision;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Next {
    Continue,
    Exit,
}

pub struct Session {
    view: View,
    current: Current,
    /// Kept while the text is edited, and in the view as long as it is not saved.
    draft: Option<Draft>,
    is_editing: bool,
    editor_pages: u64,
    /// Until then nobody could type in the text box.
    is_read: bool,
    requests: Requests,
}

impl Session {
    pub fn new(view: View, current: Current) -> Self {
        Self {
            view,
            current,
            draft: None,
            is_editing: false,
            editor_pages: 0,
            is_read: false,
            requests: Requests::default(),
        }
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.current.get().path().map(Path::to_owned)
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.requests.wake_at()
    }

    pub fn page_loaded(&mut self) {
        self.view.show();
        if self.is_editing {
            self.requests.start(Instant::now());
        }
    }

    pub fn load(&self) {
        let loaded = self.view.load(&self.current.get().address());
        if let Err(error) = loaded {
            dialog::show_error(self.view.window(), &error);
        }
    }

    pub fn toggle(&mut self) -> Next {
        if self.is_editing {
            return self.request(Action::View);
        }
        self.edit();
        Next::Continue
    }

    /// Runs the action, in the editor as soon as the latest text is known.
    pub fn request(&mut self, action: Action) -> Next {
        if !self.is_editing {
            return self.run(action, true);
        }
        let question = self.ask();
        self.requests.wait(action, question, Instant::now());
        Next::Continue
    }

    pub fn answered(&mut self, question: u64, reading: Reading) -> Next {
        let Some(actions) = self.requests.answer(question) else {
            return Next::Continue;
        };
        let is_latest = match reading {
            Reading::Text(text) => {
                if let Some(draft) = &mut self.draft {
                    draft.set_text(text);
                }
                self.is_read = true;
                self.show_state();
                true
            }
            Reading::Unchanged => true,
            Reading::Unavailable => !self.is_read,
        };
        self.run_all(actions, is_latest)
    }

    pub fn wake(&mut self) -> Next {
        let now = Instant::now();
        if self.requests.is_due(now) {
            self.ask();
        }
        let actions = self.requests.overdue(now);
        self.run_all(actions, false)
    }

    fn ask(&mut self) -> u64 {
        let question = self.requests.ask();
        // Without an answer the actions run after a while with the text known until then.
        let _ = self
            .view
            .read_editor(&self.current.get().address(), question);
        question
    }

    fn run_all(&mut self, actions: Vec<Action>, is_latest: bool) -> Next {
        for action in actions {
            if self.run(action, is_latest) == Next::Exit {
                return Next::Exit;
            }
        }
        Next::Continue
    }

    /// `is_latest` is false when the editor may have text that never arrived.
    fn run(&mut self, action: Action, is_latest: bool) -> Next {
        match action {
            Action::Save => self.save(),
            Action::View if is_latest && self.is_editing => self.stop_editing(),
            Action::View => {}
            Action::Open => {
                if self.may_discard(is_latest)
                    && let Some(path) =
                        dialog::pick_file(self.view.window(), self.path().as_deref())
                {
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

    fn may_discard(&mut self, is_latest: bool) -> bool {
        let Some(draft) = &mut self.draft else {
            return true;
        };
        if is_latest && !draft.is_dirty() {
            return true;
        }
        match saving::ask(self.view.window(), draft) {
            Decision::Saved => self.text_is_saved(),
            Decision::Discard => {}
            Decision::Stay => return false,
        }
        true
    }

    fn save(&mut self) {
        if let Some(draft) = &mut self.draft
            && saving::save(self.view.window(), draft)
        {
            self.text_is_saved();
        }
    }

    fn text_is_saved(&mut self) {
        if !self.is_editing
            && let Some(path) = self.path()
        {
            // From now on the view shows the file again.
            self.draft = None;
            self.current.set(Content::File(path));
            self.view.text_is_saved();
        }
        self.show_state();
    }

    fn edit(&mut self) {
        if self.draft.is_some() || self.open_draft() {
            self.show_editor();
        }
    }

    fn open_draft(&mut self) -> bool {
        let Some(path) = self.path() else {
            return false;
        };
        match Draft::open(&path) {
            Ok(draft) => self.draft = Some(draft),
            Err(error) => {
                dialog::show_edit_error(self.view.window(), &error);
                return false;
            }
        }
        true
    }

    fn show_editor(&mut self) {
        let Some(draft) = &self.draft else {
            return;
        };
        self.editor_pages += 1;
        let content = Content::Editor(draft.document(), self.editor_pages);
        self.show(content, true);
    }

    fn stop_editing(&mut self) {
        match self.draft.take_if(|draft| !draft.is_dirty()) {
            Some(_) => {
                if let Some(path) = self.path() {
                    self.show_file(path);
                }
            }
            None => {
                if let Some(draft) = &self.draft {
                    self.show(Content::Unsaved(draft.document()), false);
                }
            }
        }
    }

    fn reload(&mut self) {
        if self.is_editing {
            if self.open_draft() {
                self.show_editor();
            }
        } else if let Some(path) = self.path() {
            self.show_file(path);
        }
    }

    fn show_file(&mut self, path: PathBuf) {
        self.draft = None;
        self.show(Content::File(path), false);
    }

    fn show(&mut self, content: Content, is_editing: bool) {
        self.requests.stop();
        self.is_read = false;
        self.is_editing = is_editing;
        self.current.set(content);
        self.show_state();
        self.load();
    }

    fn show_state(&self) {
        let is_dirty = self.draft.as_ref().is_some_and(Draft::is_dirty);
        self.view.block_shutdown(is_dirty);
        let title = window_title(self.path().as_deref(), is_dirty);
        self.view.window().set_title(&title);
    }
}
