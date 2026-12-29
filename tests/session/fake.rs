//! Stands in for the window: a page with a text box that behaves like the script expects, and
//! a user who answers the dialogs as told before.

use std::cell::{Ref, RefCell, RefMut};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mdreader::content::{Content, Current};
use mdreader::document::{EditError, Question, SaveError};
use mdreader::session::{Action, Choice, Next, Session, Ui};
use mdreader::view::editor::{self, Place, Reading};

#[derive(Default)]
pub struct State {
    /// The page that is visible, and the one that will replace it.
    pub shown: String,
    pub loading: Option<String>,
    pub text: Option<String>,
    pub is_locked: bool,
    last_read: Option<(String, u64)>,
    pub place: Place,
    pub questions: VecDeque<editor::Question>,

    pub is_dirty: bool,
    pub title: Option<PathBuf>,
    /// What the user has seen, in order.
    pub dialogs: Vec<String>,
    pub choices: VecDeque<Choice>,
    /// Answers to every question with two buttons, `true` for going on.
    pub agrees: VecDeque<bool>,
    pub picks: VecDeque<Option<PathBuf>>,
}

#[derive(Default)]
pub struct Fake(RefCell<State>);

impl Fake {
    fn dialog(&self, text: impl Into<String>) -> RefMut<'_, State> {
        let mut state = self.0.borrow_mut();
        state.dialogs.push(text.into());
        state
    }

    fn agree(&self, text: impl Into<String>) -> bool {
        let answer = self.dialog(text).agrees.pop_front();
        answer.expect("the test expects this question")
    }

    fn pick(&self, text: &str) -> Option<PathBuf> {
        let pick = self.dialog(text).picks.pop_front();
        pick.expect("the test expects a picker")
    }
}

impl Ui for Fake {
    fn load(&self, address: &str) {
        self.0.borrow_mut().loading = Some(address.to_owned());
    }
    fn read_editor(&self, question: &editor::Question) {
        self.0.borrow_mut().questions.push_back(question.clone());
    }
    fn show_state(&self, path: Option<&Path>, is_dirty: bool) {
        let mut state = self.0.borrow_mut();
        state.title = path.map(Path::to_owned);
        state.is_dirty = is_dirty;
    }
    fn text_is_saved(&self) {}
    fn pick_file(&self, _: Option<&Path>) -> Option<PathBuf> {
        self.pick("open")
    }
    fn pick_copy(&self, _: &Path) -> Option<PathBuf> {
        self.pick("copy")
    }
    fn ask_to_save(&self, _: &Path) -> Choice {
        let choice = self.dialog("save?").choices.pop_front();
        choice.expect("the test expects this question")
    }
    fn ask_to_continue(&self, question: &Question) -> bool {
        self.agree(format!("{question:?}"))
    }
    fn show_save_error(&self, _: &SaveError) -> bool {
        self.agree("not saved")
    }
    fn ask_to_wait(&self, _: &Path) -> bool {
        self.agree("wait?")
    }
    fn show_edit_error(&self, _: &EditError) {
        self.dialog("not editable");
    }
    fn show_crash(&self) {
        self.dialog("crash");
    }
}

/// A window with one file in a folder of its own.
pub struct Window {
    pub session: Session<Fake>,
    current: Current,
    pub now: Instant,
    pub folder: PathBuf,
    pub file: PathBuf,
}

impl Window {
    pub fn new(name: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("session-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("folder is created");
        let file = folder.join("a.md");
        fs::write(&file, "old").expect("file is written");
        let current = Current::new(Content::File(file.clone()));
        let mut window = Self {
            session: Session::new(Fake::default(), current.clone()),
            current,
            now: Instant::now(),
            folder,
            file,
        };
        window.session.load();
        window.finish_load();
        window
    }

    pub fn editing(name: &str) -> Self {
        let mut window = Self::new(name);
        window.edit();
        window
    }

    pub fn edit(&mut self) {
        assert_eq!(self.session.toggle(self.now), Next::Continue);
        self.finish_load();
        assert_eq!(self.pass(0), Next::Continue);
        assert_eq!(self.reply(), Next::Continue);
        assert!(!self.state().is_locked);
    }

    pub fn state(&self) -> Ref<'_, State> {
        self.session.ui().0.borrow()
    }

    pub fn state_mut(&self) -> RefMut<'_, State> {
        self.session.ui().0.borrow_mut()
    }

    pub fn on_disk(&self) -> String {
        fs::read_to_string(&self.file).expect("file is readable")
    }

    pub fn dialogs(&self) -> Vec<String> {
        std::mem::take(&mut self.state_mut().dialogs)
    }

    /// Returns whether the text box took it.
    pub fn type_text(&self, typed: &str) -> bool {
        let mut state = self.state_mut();
        let is_locked = state.is_locked;
        match &mut state.text {
            Some(text) if !is_locked => {
                text.push_str(typed);
                true
            }
            _ => false,
        }
    }

    pub fn request(&mut self, action: Action) -> Next {
        self.session.request(action, self.now)
    }

    pub fn pass(&mut self, milliseconds: u64) -> Next {
        self.now += Duration::from_millis(milliseconds);
        self.session.wake(self.now)
    }

    pub fn finish_load(&mut self) {
        let mut state = self.state_mut();
        state.shown = state.loading.take().expect("a page is loading");
        assert_eq!(state.shown, self.current.get().address());
        state.text = match &*self.current.get() {
            Content::Editor(document, _) => Some(document.text().to_owned()),
            _ => None,
        };
        state.is_locked = true;
        state.last_read = None;
        state.place = Place::default();
        drop(state);
        self.session.page_loaded(self.now);
    }

    /// Runs the script for the oldest question, without telling the session yet.
    pub fn read(&mut self) -> (u64, Reading) {
        let mut state = self.state_mut();
        let question = state.questions.pop_front().expect("there is a question");
        let Some(text) = state
            .text
            .clone()
            .filter(|_| state.shown == question.address)
        else {
            return (question.number, Reading::Unavailable);
        };
        if state.last_read.is_none() {
            state.place = question.place;
        }
        state.is_locked = question.is_locked;
        let is_known = state.last_read == Some((text.clone(), question.received));
        if !is_known {
            state.last_read = Some((text.clone(), question.number));
        }
        let reading = Reading::Editor(state.place, (!is_known).then_some(text));
        (question.number, reading)
    }

    /// Answers all questions, also those that the answers lead to.
    pub fn reply(&mut self) -> Next {
        while !self.state().questions.is_empty() {
            let (number, reading) = self.read();
            if self.session.answered(number, reading) == Next::Exit {
                return Next::Exit;
            }
        }
        Next::Continue
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}
