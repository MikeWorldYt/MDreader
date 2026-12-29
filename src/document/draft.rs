//! The text being edited, with all that is needed to write it back the way the file was.

use std::fs::OpenOptions;
use std::io;
use std::path::{Path, PathBuf};

use super::draft_error::{EditError, Question, SaveError};
use super::encoding::{Charset, decode};
use super::line_ending::{self, LineEnding};
use super::load::{MAX_SIZE, read_error};
use super::replace;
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
