//! A document as text, and the reasons a file cannot become one.
//! Knows nothing about windows or HTML.

mod load;

use std::fmt;
use std::path::Path;

pub use load::load;

#[derive(Debug)]
pub struct Document {
    pub name: String,
    pub text: String,
}

impl Document {
    pub fn is_mdx(&self) -> bool {
        Path::new(&self.name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("mdx"))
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
