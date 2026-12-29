//! What the window shows, shared with the threads that write its pages.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use crate::document::Document;
use crate::local_url;

#[derive(Debug, Default)]
pub enum Content {
    #[default]
    Nothing,
    File(PathBuf),
    /// Text that is not in the file yet, formatted like a file.
    Unsaved(Document),
    /// Text in a text box. The number tells each page of it from the one before.
    Editor(Document, u64),
}

impl Content {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Nothing => None,
            Self::File(path) => Some(path),
            Self::Unsaved(document) | Self::Editor(document, _) => Some(document.path()),
        }
    }

    /// Path and query of its page, the only one that is answered.
    pub fn address(&self) -> String {
        match self {
            Self::Editor(_, page) => local_url::editor(*page),
            _ => "/".to_owned(),
        }
    }
}

#[derive(Clone, Default)]
pub struct Current(Arc<Mutex<Arc<Content>>>);

impl Current {
    pub fn new(content: Content) -> Self {
        Self(Arc::new(Mutex::new(Arc::new(content))))
    }

    pub fn get(&self) -> Arc<Content> {
        Arc::clone(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn set(&self, content: Content) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(content);
    }
}
