//! The text being edited, with all that is needed to write it back the way the file was.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use super::draft_error::{EditError, Question, SaveError};
use super::encoding::{Charset, decode};
use super::line_ending::{self, LineEnding};
use super::load::{MAX_SIZE, read_error};
use super::replace;
use super::{Document, LoadError, MAX_FORMATTED, read};

const BYTE_ORDER_MARK: char = '\u{feff}';

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    path: PathBuf,
    /// The file behind `path`, which may be a link.
    target: PathBuf,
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
        // First, so that the text and the place to save it belong to the same file.
        let target = resolve(path);
        let on_disk = read(&target, MAX_SIZE).map_err(EditError::Load)?;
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
        match OpenOptions::new().write(true).open(&target) {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(EditError::ReadOnly);
            }
            Err(error) => return Err(EditError::Load(read_error(&error))),
            Ok(_) => {}
        }
        let split = line_ending::split(&decoded.text);
        Ok(Self {
            path: path.to_owned(),
            target,
            saved: split.text.clone(),
            text: split.text,
            on_disk,
            charset: decoded.charset,
            ending: split.ending,
            has_mixed_endings: split.is_mixed,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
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
        // An error means that the file is missing, which is noticed below.
        if let Ok(now) = fs::canonicalize(&self.path)
            && !is_same(&now, &self.target)
        {
            return Err(SaveError::Moved(now));
        }
        match read(&self.target, MAX_SIZE) {
            Ok(bytes) if bytes == self.on_disk => {
                if !self.is_dirty() {
                    return Ok(());
                }
            }
            Ok(_) | Err(LoadError::TooLarge(..)) => ask(agreed, Question::ChangedOnDisk)?,
            Err(LoadError::NotFound) => ask(agreed, Question::Deleted)?,
            Err(error) => return Err(SaveError::Unreadable(error)),
        }
        self.write(self.target.clone(), agreed)
    }

    /// From then on this is the file of the draft. Whether to replace one must be asked before.
    pub fn save_as(&mut self, path: &Path, agreed: &[Question]) -> Result<(), SaveError> {
        self.write(resolve(path), agreed)?;
        self.path = path.to_owned();
        Ok(())
    }

    fn write(&mut self, target: PathBuf, agreed: &[Question]) -> Result<(), SaveError> {
        let (charset, bytes) = self.encode(agreed)?;
        replace::replace(&target, &bytes).map_err(SaveError::Write)?;
        // A file that was missing had no real path until now.
        self.target = resolve(&target);
        self.on_disk = bytes;
        self.charset = charset;
        self.has_mixed_endings = false;
        self.saved.clone_from(&self.text);
        Ok(())
    }

    fn encode(&self, agreed: &[Question]) -> Result<(Charset, Vec<u8>), SaveError> {
        if self.has_mixed_endings {
            ask(agreed, Question::MixedEndings(self.ending))?;
        }
        let text = self.ending.apply(&self.text);
        if let Some(bytes) = self.charset.encode(&text) {
            return Ok((self.charset, bytes));
        }
        if self.charset != Charset::Utf8 {
            ask(agreed, Question::ToUtf8)?;
        }
        let mut text = text.as_str();
        if text.starts_with(BYTE_ORDER_MARK) {
            ask(agreed, Question::WithoutMark)?;
            text = text.trim_start_matches(BYTE_ORDER_MARK);
        }
        let bytes = Charset::Utf8.encode(text).ok_or(SaveError::NotText)?;
        Ok((Charset::Utf8, bytes))
    }
}

fn ask(agreed: &[Question], question: Question) -> Result<(), SaveError> {
    if agreed.contains(&question) {
        Ok(())
    } else {
        Err(SaveError::Ask(question))
    }
}

/// Some disks cannot tell the real path. Links on them are replaced by a file.
fn resolve(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// Renaming a file only from `a.md` to `A.md` does not make it another one.
fn is_same(one: &Path, other: &Path) -> bool {
    let name = |path: &Path| path.to_string_lossy().to_lowercase();
    name(one) == name(other)
}
