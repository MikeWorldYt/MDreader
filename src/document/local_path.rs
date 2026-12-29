//! Finds the local files a document names. The names are untrusted: opening a network or
//! device path is harmful in itself, so names are checked before the disk is touched.

use std::ffi::OsString;
use std::iter;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf};

const IMAGE_TYPES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("bmp", "image/bmp"),
    ("ico", "image/x-icon"),
    ("svg", "image/svg+xml"),
];
pub const MAX_IMAGE_SIZE: u64 = 50 * 1024 * 1024;
const NOTE_TYPES: &[&str] = &["md", "mdx"];
/// Far above real paths. Keeps hostile names out of messages and system calls.
const MAX_LENGTH: usize = 1024;
/// Each part of a path is a visit to the disk. Real paths have fewer.
const MAX_COMPONENTS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Image,
    Note,
}

/// Judges only the text of a path, without touching the disk.
pub fn is_allowed(relative: &str, kind: Kind) -> bool {
    checked(relative, kind).is_some()
}

/// How many visits to the disk `Folder::find` may need for this path.
pub fn cost(relative: &str, kind: Kind) -> usize {
    checked(relative, kind).map_or(0, |path| path.components().count() + 2)
}

/// Returns an allowed path without its `.` and `name/..` parts.
fn checked(relative: &str, kind: Kind) -> Option<PathBuf> {
    let path = Path::new(relative);
    // A colon would name a drive or a hidden data stream.
    let is_hostile = |c: char| c == ':' || c.is_control();
    if !has_type(path, kind) || relative.len() > MAX_LENGTH || relative.contains(is_hostile) {
        return None;
    }
    let mut short = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match short.components().next_back() {
                Some(Component::Normal(_)) => {
                    short.pop();
                }
                _ => short.push(component),
            },
            Component::Normal(name) if is_ordinary_name(&name.to_string_lossy()) => {
                short.push(name);
            }
            _ => return None,
        }
    }
    (short.components().count() <= MAX_COMPONENTS).then_some(short)
}

fn has_type(path: &Path, kind: Kind) -> bool {
    match kind {
        Kind::Image => image_type(path).is_some(),
        Kind::Note => extension(path).is_some_and(|given| NOTE_TYPES.contains(&given.as_str())),
    }
}

pub fn image_type(path: &Path) -> Option<&'static str> {
    let given = extension(path)?;
    let known = IMAGE_TYPES.iter().find(|(known, _)| given == *known);
    known.map(|&(_, media_type)| media_type)
}

fn extension(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

fn is_ordinary_name(name: &str) -> bool {
    // Windows drops these endings, so the file opened would not be the file checked.
    if name.ends_with(['.', ' ']) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or_default();
    let stem = stem.trim_end().to_ascii_uppercase();
    let port = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    let is_port = port.is_some_and(|number| {
        let mut digits = number.chars();
        digits
            .next()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
            && digits.next().is_none()
    });
    !is_port
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
}

/// The folder of a document, where its relative paths start.
#[derive(Clone)]
pub struct Folder(PathBuf);

impl Folder {
    pub fn of(document: &Path) -> Option<Self> {
        document.parent()?.canonicalize().ok().map(Self)
    }

    pub fn find(&self, relative: &str, kind: Kind) -> Option<PathBuf> {
        let relative = checked(relative, kind)?;
        let mut target = self.0.clone();
        for component in relative.components() {
            match component {
                Component::ParentDir => {
                    target.pop();
                }
                Component::Normal(name) => {
                    target.push(name);
                    // Following a link to a network share would already contact its server.
                    if target.symlink_metadata().ok()?.is_symlink() {
                        return None;
                    }
                }
                _ => {}
            }
        }
        let target = target.canonicalize().ok()?;
        let is_same_drive = target.components().next() == self.0.components().next();
        // The type is checked again, because a short name such as `A~1.MD` can hide another.
        (is_same_drive && has_type(&target, kind) && target.is_file())
            .then(|| without_verbatim_prefix(target))
    }

    /// Whether a path leads to the note called `name` in this folder. Judges only the text.
    pub fn is_note(&self, relative: &str, name: &str) -> bool {
        checked(relative, Kind::Note).is_some_and(|relative| {
            let mut target = self.0.clone();
            for component in relative.components() {
                match component {
                    Component::ParentDir => {
                        target.pop();
                    }
                    _ => target.push(component),
                }
            }
            let comparable = |path: &Path| path.to_string_lossy().to_lowercase();
            comparable(&target) == comparable(&self.0.join(name))
        })
    }

    /// The relative path of a file from `find`, which is the same for every way to write it.
    pub fn path_to(&self, file: &Path) -> Option<String> {
        let folder = without_verbatim_prefix(self.0.clone());
        let pairs = folder.components().zip(file.components());
        let shared = pairs.take_while(|(folder, file)| folder == file).count();
        let up = iter::repeat_n(Some(".."), folder.components().count() - shared);
        let down = file.components().skip(shared);
        let names = up.chain(down.map(|name| name.as_os_str().to_str()));
        Some(names.collect::<Option<Vec<_>>>()?.join("/"))
    }
}

/// `\\?\C:\a` is correct but unfamiliar to readers and refused by the file picker.
fn without_verbatim_prefix(path: PathBuf) -> PathBuf {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    let starts_with = |prefix: &str| {
        wide.iter()
            .copied()
            .take(prefix.len())
            .eq(prefix.encode_utf16())
    };
    let short = if starts_with(r"\\?\UNC\") {
        let mut short: Vec<u16> = r"\\".encode_utf16().collect();
        short.extend(&wide[r"\\?\UNC\".len()..]);
        short
    } else if starts_with(r"\\?\") && wide.get(5) == Some(&u16::from(b':')) {
        wide[r"\\?\".len()..].to_vec()
    } else {
        return path;
    };
    OsString::from_wide(&short).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_only_known_prefixes() {
        for (long, short) in [
            (r"\\?\C:\a b\ñ.md", r"C:\a b\ñ.md"),
            (r"\\?\UNC\server\share\a.md", r"\\server\share\a.md"),
            (r"\\?\Volume{1}\a.md", r"\\?\Volume{1}\a.md"),
            (r"C:\a.md", r"C:\a.md"),
        ] {
            assert_eq!(without_verbatim_prefix(long.into()), Path::new(short));
        }
    }

    #[test]
    fn detours_are_removed_before_the_disk_is_touched() {
        for (written, short) in [
            ("a/../b.md", "b.md"),
            ("./a/./b/../../../c.md", "../c.md"),
            (r"..\..\a/..\b.md", "../../b.md"),
        ] {
            let found = checked(written, Kind::Note);
            assert_eq!(found.as_deref(), Some(Path::new(short)), "{written}");
        }
        let detours = format!("{}a.md", "x/../".repeat(200));
        assert_eq!(cost(&detours, Kind::Note), 3);
        for part in ["x/", "../"] {
            assert!(is_allowed(&format!("{}a.md", part.repeat(31)), Kind::Note));
            assert!(!is_allowed(&format!("{}a.md", part.repeat(32)), Kind::Note));
        }
    }
}
