//! Finds the local images of one page and limits what they may cost, because a small document
//! can name many images, or one large image in many ways.

use std::collections::{HashMap, HashSet};
use std::fs;

use crate::document::local_path::{self, Folder, Kind, MAX_IMAGE_SIZE};
use crate::local_url;

/// A visit to the disk takes far longer than formatting a line, so a file full of images
/// would take minutes.
const MAX_DISK_VISITS: usize = 10_000;
const MAX_FILES: usize = 1_000;
/// The webview keeps every image of the page in memory.
const MAX_TOTAL_SIZE: u64 = 500 * 1024 * 1024;

pub struct Images {
    /// Without a folder no local image can be found.
    folder: Option<Folder>,
    /// Every path looked for so far, with `None` for images that cannot be shown.
    addresses: HashMap<String, Option<String>>,
    /// The addresses given out. Equal files have equal addresses.
    files: HashSet<String>,
    disk_visits: usize,
    total_size: u64,
}

impl Images {
    pub fn new(folder: Option<Folder>) -> Self {
        Self {
            folder,
            addresses: HashMap::new(),
            files: HashSet::new(),
            disk_visits: 0,
            total_size: 0,
        }
    }

    /// `None` when the image cannot be shown or the page already has too many.
    pub fn address(&mut self, path: &str) -> Option<String> {
        if !local_path::is_allowed(path, Kind::Image) {
            return None;
        }
        if let Some(address) = self.addresses.get(path) {
            return address.clone();
        }
        self.disk_visits += local_path::cost(path, Kind::Image);
        if self.disk_visits > MAX_DISK_VISITS {
            return None;
        }
        let address = self.find(path);
        self.addresses.insert(path.to_owned(), address.clone());
        address
    }

    fn find(&mut self, path: &str) -> Option<String> {
        let folder = self.folder.as_ref()?;
        let file = folder.find(path, Kind::Image)?;
        let address = local_url::write(local_url::IMAGE, &folder.path_to(&file)?);
        if self.files.contains(&address) {
            return Some(address);
        }
        let size = fs::metadata(&file).ok()?.len();
        let is_too_much = size > MAX_IMAGE_SIZE
            || self.total_size + size > MAX_TOTAL_SIZE
            || self.files.len() == MAX_FILES;
        if is_too_much {
            return None;
        }
        self.total_size += size;
        self.files.insert(address.clone());
        Some(address)
    }
}
