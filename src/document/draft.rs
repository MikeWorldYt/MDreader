//! The text being edited, with all that is needed to write it back the way the file was.

use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::{fmt, io};

use super::encoding::{Charset, decode};
use super::line_ending::{self, LineEnding};
use super::load::{MAX_SIZE, read_error};
use super::replace::{self, Failure};
use super::{Document, LoadError, MAX_FORMATTED, read};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    path: PathBuf,
    /// With `\n` only, like `saved`.
    text: String,
    saved: String,
    /// The file as last read or written, to notice changes by other programs.
    on_disk: Vec<u8>,
    charset: Charset,
    ending: LineEnding,
    has_mixed_endings: bool,
}

impl Draft {
    /// Refuses files that could not be saved without changing more than the user did.
    pub fn open(path: &Path) -> Result<Self, EditError> {
        let on_disk = read(path, MAX_SIZE).map_err(EditError::Load)?;
        let decoded = decode(on_disk.clone()).map_err(EditError::Load)?;
        if decoded.text.len() > MAX_FORMATTED {
            return Err(EditError::TooLarge);
        }
        let again = decoded.charset.encode(&decoded.text);
        if decoded.is_damaged || again.as_ref() != Some(&on_disk) {
            return Err(EditError::Damaged);
        }
        // UTF-16 may have them, but HTML replaces them.
        if decoded.text.contains('\0') {
            return Err(EditError::NotEditable);
        }
        match OpenOptions::new().write(true).open(path) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(EditError::ReadOnly);
            }
            Err(error) => return Err(EditError::Load(read_error(&error))),
            Ok(_) => {}
        }
        let split = line_ending::split(&decoded.text);
        Ok(Self {
            path: path.to_owned(),
            saved: split.text.clone(),
            text: split.text,
            on_disk,
            charset: decoded.charset,
            ending: split.ending,
            has_mixed_endings: split.is_mixed,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// `text` must have only `\n`, as a text box gives it.
    pub fn set_text(&mut self, text: String) {
        self.text = text;
    }

    pub fn is_dirty(&self) -> bool {
        self.text != self.saved
    }

    pub fn document(&self) -> Document {
        let mut document = Document::new(&self.path, self.text.as_str());
        if let Some(notice) = self.charset.notice() {
            document.add_notice(notice);
        }
        document
    }

    /// Stops at the first question that is not in `agreed`, before anything is written.
    pub fn save(&mut self, agreed: &[Question]) -> Result<(), SaveError> {
        let ask = |question| match agreed.contains(&question) {
            true => Ok(()),
            false => Err(SaveError::Ask(question)),
        };
        match read(&self.path, MAX_SIZE) {
            Ok(bytes) if bytes == self.on_disk => {
                if !self.is_dirty() {
                    return Ok(());
                }
            }
            Ok(_) | Err(LoadError::TooLarge(..)) => ask(Question::ChangedOnDisk)?,
            Err(LoadError::NotFound) => ask(Question::Deleted)?,
            Err(error) => return Err(SaveError::Unreadable(error)),
        }
        if self.has_mixed_endings {
            ask(Question::MixedEndings(self.ending))?;
        }
        let text = self.ending.apply(&self.text);
        let mut charset = self.charset;
        let mut bytes = charset.encode(&text);
        if bytes.is_none() && charset != Charset::Utf8 {
            ask(Question::ToUtf8)?;
            charset = Charset::Utf8;
            bytes = charset.encode(&text);
        }
        let bytes = bytes.ok_or(SaveError::NotText)?;
        replace::replace(&self.path, &bytes).map_err(SaveError::Write)?;
        self.on_disk = bytes;
        self.charset = charset;
        self.has_mixed_endings = false;
        self.saved.clone_from(&self.text);
        Ok(())
    }
}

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
        }
    }
}

#[derive(Debug)]
pub enum SaveError {
    Ask(Question),
    /// The file could not be compared with the one that was opened.
    Unreadable(LoadError),
    NotText,
    Write(Failure),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ask(question) => question.fmt(f),
            Self::Unreadable(error) => error.fmt(f),
            Self::NotText => f.write_str("The text has characters that no text file can hold."),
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
                    Some(kept) => write!(f, "\n\nYour text is in {}", kept.display()),
                    None => Ok(()),
                }
            }
        }
    }
}

impl std::error::Error for SaveError {}
