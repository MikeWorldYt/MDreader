//! Why a file cannot be edited or saved, and what to ask before saving it.

use std::path::{Path, PathBuf};
use std::{fmt, io};

use super::LoadError;
use super::line_ending::LineEnding;
use super::load::read_error;
use super::replace::Failure;

/// Why a file that can be shown cannot be edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    Load(LoadError),
    Damaged,
    TooLarge,
    NotEditable,
    ReadOnly,
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Load(error) => return error.fmt(f),
            Self::Damaged => {
                "Some of its characters could not be read, and saving would lose them."
            }
            Self::TooLarge => "It is larger than 2 MB.",
            Self::NotEditable => "It contains characters that a text box cannot hold.",
            Self::ReadOnly => "It is read-only, or you do not have permission to change it.",
        })
    }
}

impl std::error::Error for EditError {}

/// What the user has to agree to before a file is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    ChangedOnDisk,
    Deleted,
    /// All of them would become this kind.
    MixedEndings(LineEnding),
    ToUtf8,
    WithoutMark,
}

impl fmt::Display for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChangedOnDisk => f.write_str(
                "Another program has changed this file since it was opened here. \
                 Saving replaces those changes.",
            ),
            Self::Deleted => f.write_str("This file no longer exists. Saving creates it again."),
            Self::MixedEndings(ending) => write!(
                f,
                "This file has different kinds of line endings. \
                 Saving makes all of them {ending}."
            ),
            Self::ToUtf8 => f.write_str(
                "The text has characters that the encoding of this file cannot hold. \
                 Saving changes the encoding to UTF-8.",
            ),
            Self::WithoutMark => f.write_str(
                "The text starts with an invisible character (a byte order mark), which this \
                 file cannot keep. Saving leaves it out.",
            ),
        }
    }
}

#[derive(Debug)]
pub enum SaveError {
    Ask(Question),
    /// The file could not be compared with the one that was opened.
    Unreadable(LoadError),
    /// The path is a link that now leads to this file.
    Moved(PathBuf),
    NotText,
    Write(Failure),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ask(question) => question.fmt(f),
            Self::Unreadable(error) => error.fmt(f),
            Self::Moved(now) => write!(
                f,
                "Its path now leads to another file, which was not changed:\n{}",
                shown(now)
            ),
            Self::NotText => {
                f.write_str("The text has a NUL character, which a text file cannot hold.")
            }
            Self::Write(Failure { error, kept }) => {
                match error.kind() {
                    io::ErrorKind::StorageFull => f.write_str("The disk is full.")?,
                    io::ErrorKind::PermissionDenied => f.write_str(
                        "It is read-only, or you do not have permission to change it \
                         or to create files in its folder.",
                    )?,
                    _ => match read_error(error) {
                        LoadError::Other(Some(code)) => {
                            write!(f, "The file cannot be written (Windows error {code}).")?;
                        }
                        LoadError::Other(None) => f.write_str("The file cannot be written.")?,
                        LoadError::NotFound => f.write_str("Its folder does not exist.")?,
                        error => error.fmt(f)?,
                    },
                }
                match kept {
                    Some(kept) => write!(f, "\n\nYour text is in {}", shown(kept)),
                    None => Ok(()),
                }
            }
        }
    }
}

impl SaveError {
    /// Whether another place could take the text.
    pub fn is_about_the_place(&self) -> bool {
        !matches!(self, Self::Ask(_) | Self::NotText)
    }
}

impl std::error::Error for SaveError {}

/// Real paths come with a prefix that says nothing to the user.
fn shown(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(share) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}
