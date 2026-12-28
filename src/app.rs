//! Owns the event loop and the only state the program has: the current file.
//! Nothing about opened files is written to disk.

use std::convert::Infallible;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};

use crate::{dialog, view};

/// The window normally waits for its first page, but not longer than this.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEvent {
    PageLoaded,
    OpenFile,
    Close,
}

/// The file shown in this window, shared with the webview callbacks.
#[derive(Clone, Default)]
pub struct CurrentFile(Arc<Mutex<Option<PathBuf>>>);

impl CurrentFile {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self(Arc::new(Mutex::new(path)))
    }

    pub fn get(&self) -> Option<PathBuf> {
        self.lock().clone()
    }

    pub fn is_none(&self) -> bool {
        self.lock().is_none()
    }

    fn set(&self, path: PathBuf) {
        *self.lock() = Some(path);
    }

    fn lock(&self) -> MutexGuard<'_, Option<PathBuf>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Returns only if the window could not be created.
pub fn run(path: Option<PathBuf>) -> Result<Infallible, Box<dyn Error>> {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let title = window_title(path.as_deref());
    let current = CurrentFile::new(path);
    let view = view::View::new(&event_loop, &title, &current)?;

    let show_at = Instant::now() + LONGEST_WAIT;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = if view.is_visible() {
            ControlFlow::Wait
        } else {
            ControlFlow::WaitUntil(show_at)
        };
        match event {
            Event::UserEvent(AppEvent::PageLoaded)
            | Event::NewEvents(StartCause::ResumeTimeReached { .. }) => view.show(),
            Event::UserEvent(AppEvent::OpenFile) => {
                if let Some(path) = dialog::pick_file(view.window(), current.get().as_deref()) {
                    let title = window_title(Some(&path));
                    current.set(path);
                    if let Err(error) = view.load(&title) {
                        dialog::show_error(view.window(), &error);
                    }
                }
            }
            Event::UserEvent(AppEvent::Close)
            | Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *control_flow = ControlFlow::Exit,
            _ => {}
        }
    })
}

fn window_title(path: Option<&Path>) -> String {
    match path {
        Some(path) => format!("{} - MDreader", crate::document::display_name(path)),
        None => "MDreader".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_shows_only_the_file_name() {
        assert_eq!(
            window_title(Some(Path::new(r"C:\docs\notes.md"))),
            "notes.md - MDreader"
        );
        assert_eq!(window_title(None), "MDreader");
    }
}
