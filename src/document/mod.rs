//! A document as text, and the reasons a file cannot become one.
//! Knows nothing about windows or HTML.

mod load;

use std::fmt;
use std::path::{Path, PathBuf};

pub use load::load;

#[derive(Debug)]
pub struct Document {
    path: PathBuf,
    text: String,
    notices: Vec<Notice>,
}

impl Document {
    pub fn new(path: impl Into<PathBuf>, text: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            text: text.into(),
            notices: Vec::new(),
        }
    }

    pub fn add_notice(&mut self, notice: Notice) {
        self.notices.push(notice);
    }

    pub fn name(&self) -> String {
        display_name(&self.path)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }

    pub fn is_mdx(&self) -> bool {
        self.path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mdx"))
    }
}

/// Something the reader should know about how the document is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    TooDeeplyNested,
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooDeeplyNested => {
                f.write_str("Too deeply nested to format. Shown as plain text.")
            }
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoadError {
    NotFound,
    AccessDenied,
    InUse,
    Folder,
    NotUtf8,
    Other(Option<i32>),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("The file does not exist."),
            Self::AccessDenied => f.write_str("Access is denied."),
            Self::InUse => f.write_str("The file is in use by another program."),
            Self::Folder => f.write_str("This is a folder, not a file."),
            Self::NotUtf8 => f.write_str("The file is not valid UTF-8 text."),
            Self::Other(Some(code)) => write!(f, "The file cannot be read (Windows error {code})."),
            Self::Other(None) => f.write_str("The file cannot be read."),
        }
    }
}

impl std::error::Error for LoadError {}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
