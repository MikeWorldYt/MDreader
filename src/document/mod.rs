//! A document as text, and the reasons a file cannot become one.
//! Knows nothing about windows or HTML.

mod draft;
mod draft_error;
mod encoding;
mod line_ending;
mod load;
pub mod local_path;
mod permissions;
mod replace;

use std::fmt;
use std::path::{Path, PathBuf};

pub use draft::Draft;
pub use draft_error::{EditError, Question, SaveError};
pub use load::{load, read};

/// Larger texts are shown without formatting and cannot be edited. Formatting this much takes
/// about one second in a release build, the longest the window waits for its first page.
pub const MAX_FORMATTED: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Document {
    path: PathBuf,
    text: String,
    notices: Vec<Notice>,
}

impl Document {
    pub fn new(path: impl Into<PathBuf>, text: impl Into<String>) -> Self {
        let mut text = text.into();
        // CRLF would otherwise reach the page and the block parsers.
        if text.contains('\r') {
            text = text.replace("\r\n", "\n");
        }
        Self {
            path: path.into(),
            text,
            notices: Vec::new(),
        }
    }

    pub fn add_notice(&mut self, notice: Notice) {
        self.notices.push(notice);
    }

    pub fn path(&self) -> &Path {
        &self.path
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
    NotUtf8,
    Damaged,
    TooLargeToFormat,
    TooDeeplyNested,
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotUtf8 => {
                "Not valid UTF-8. Shown as Windows-1252; some characters may be wrong."
            }
            Self::Damaged => "Some characters could not be read. They are shown as \u{fffd}.",
            Self::TooLargeToFormat => "Too large to format. Shown as plain text.",
            Self::TooDeeplyNested => "Too deeply nested to format. Shown as plain text.",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    NotFound,
    AccessDenied,
    InUse,
    Folder,
    NotText,
    /// Size and limit in bytes.
    TooLarge(u64, u64),
    /// Size of the page and limit in bytes.
    TooLargeToShow(u64, u64),
    Other(Option<i32>),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("The file does not exist."),
            Self::AccessDenied => f.write_str("Access is denied."),
            Self::InUse => f.write_str("The file is in use by another program."),
            Self::Folder => f.write_str("This is a folder, not a file."),
            Self::NotText => f.write_str("This does not look like a text file."),
            Self::TooLarge(size, limit) => write!(
                f,
                "The file is too large: {} MB. The limit is {} MB.",
                megabytes(*size),
                megabytes(*limit)
            ),
            Self::TooLargeToShow(size, limit) => write!(
                f,
                "The file would become a page of {} MB. The limit is {} MB.",
                megabytes(*size),
                megabytes(*limit)
            ),
            Self::Other(Some(code)) => write!(f, "The file cannot be read (Windows error {code})."),
            Self::Other(None) => f.write_str("The file cannot be read."),
        }
    }
}

impl std::error::Error for LoadError {}

/// Rounded up, so that a file just over the limit is not shown as equal to it.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / 1024.0 / 1024.0 * 10.0).ceil() / 10.0
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
