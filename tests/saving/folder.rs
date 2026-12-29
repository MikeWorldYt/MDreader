//! What the tests about saving share: a folder of their own and short ways to ask.

use std::fs;
use std::path::{Path, PathBuf};

use mdreader::document::{Draft, Question, SaveError};

/// A folder of its own for each test, removed at the end.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("saving-{name}"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("folder is created");
        Self(path)
    }

    pub fn file(&self, name: &str, content: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, content).expect("file is written");
        path
    }

    pub fn names(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.0).expect("folder is readable");
        let mut names: Vec<_> = entries
            .map(|entry| entry.expect("entry is readable").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn open(path: &Path) -> Draft {
    Draft::open(path).expect("file can be edited")
}

pub fn asked(result: Result<(), SaveError>) -> Option<Question> {
    match result {
        Err(SaveError::Ask(question)) => Some(question),
        _ => None,
    }
}
