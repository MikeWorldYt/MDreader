//! The event loop: passes what happens in the window to the session.

use std::convert::Infallible;
use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use url::Url;

use crate::content::{Content, Current};
use crate::document::display_name;
use crate::document::local_path::{Folder, Kind};
use crate::session::{Action, Next, Session};
use crate::view::View;
use crate::view::editor::Reading;
use crate::{dialog, shell};

/// The window normally waits for its first page, but not longer than this.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEvent {
    PageLoaded,
    /// The process that shows the page has ended.
    PageCrashed,
    LoadAgain,
    /// A path relative to the current file, as written in the document.
    OpenNote(String),
    OpenWeb(Url),
    ToggleEditor,
    /// Leaves the current text, or needs all of it.
    Request(Action),
    /// The answer to the question with this number.
    EditorText(u64, Reading),
    InsertTab,
}

/// Returns only if the window could not be created.
pub fn run(path: Option<PathBuf>) -> Result<Infallible, Box<dyn Error>> {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let title = window_title(path.as_deref(), false);
    let current = Current::new(path.map_or(Content::Nothing, Content::File));
    let view = View::new(&event_loop, &title, &current)?;
    let mut session = Session::new(view, current);

    let show_at = Instant::now() + LONGEST_WAIT;

    event_loop.run(move |event, _, control_flow| {
        let next = match event {
            Event::UserEvent(event) => handle(&mut session, event),
            Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                session.ui().show();
                session.wake(Instant::now())
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => session.request(Action::Close, Instant::now()),
            _ => Next::Continue,
        };
        let wake_at = if session.ui().is_visible() {
            session.wake_at()
        } else {
            Some(show_at)
        };
        *control_flow = match (next, wake_at) {
            (Next::Exit, _) => ControlFlow::Exit,
            (Next::Continue, Some(at)) => ControlFlow::WaitUntil(at),
            (Next::Continue, None) => ControlFlow::Wait,
        };
    })
}

fn handle(session: &mut Session<View>, event: AppEvent) -> Next {
    let now = Instant::now();
    match event {
        AppEvent::PageLoaded => {
            session.ui().show();
            session.page_loaded(now);
        }
        AppEvent::PageCrashed => session.page_crashed(),
        AppEvent::LoadAgain => session.load(),
        AppEvent::OpenNote(relative) => {
            if let Err(error) = open_note(session.path().as_deref(), &relative) {
                dialog::show_link_error(session.ui().window(), &error);
            }
        }
        AppEvent::OpenWeb(url) => {
            if let Err(error) = shell::open_web(&url) {
                dialog::show_link_error(session.ui().window(), &error);
            }
        }
        AppEvent::ToggleEditor => return session.toggle(now),
        AppEvent::Request(action) => return session.request(action, now),
        AppEvent::EditorText(question, text) => return session.answered(question, text),
        AppEvent::InsertTab => session.ui().insert_tab(),
    }
    Next::Continue
}

fn open_note(current: Option<&Path>, relative: &str) -> io::Result<()> {
    let note = current
        .and_then(Folder::of)
        .and_then(|folder| folder.find(relative, Kind::Note))
        .ok_or_else(|| io::Error::other("The note does not exist or is not a local file."))?;
    shell::open_note(&note)
}

pub fn window_title(path: Option<&Path>, is_dirty: bool) -> String {
    let mark = if is_dirty { "*" } else { "" };
    match path {
        Some(path) => format!("{mark}{} - MDreader", display_name(path)),
        None => "MDreader".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_shows_the_file_name_and_unsaved_changes() {
        let path = Some(Path::new(r"C:\docs\notes.md"));
        assert_eq!(window_title(path, false), "notes.md - MDreader");
        assert_eq!(window_title(path, true), "*notes.md - MDreader");
        assert_eq!(window_title(None, false), "MDreader");
    }
}
