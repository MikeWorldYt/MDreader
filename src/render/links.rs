//! Decides where links and images may point, and says where they do. Local ones get an
//! address that `view` can answer; everything else that is not a web link loses its target.

use std::borrow::Cow;
use std::sync::{Mutex, PoisonError};

use pulldown_cmark::{CowStr, Event, Tag, TagEnd};
use url::{ParseError, Url};

use super::images::Images;
use crate::document::Document;
use crate::document::local_path::{self, Folder, Kind};
use crate::local_url;

/// An embedded image is its own address, which can be megabytes long.
const MAX_DESCRIPTION: usize = 200;

pub const SCHEMES: [&str; 3] = ["http", "https", "mailto"];

pub struct Rewriter {
    folder: Option<Folder>,
    /// File name of the document.
    name: String,
    state: Mutex<State>,
}

struct State {
    images: Images,
    /// The address in the link being read, until its tooltip takes it.
    address: Option<String>,
}

impl Rewriter {
    pub fn new(document: &Document) -> Self {
        let folder = Folder::of(document.path());
        Self {
            folder: folder.clone(),
            name: document.name(),
            state: Mutex::new(State {
                images: Images::new(folder),
                address: None,
            }),
        }
    }

    /// Runs on every attribute that is left after sanitising, so it also covers raw HTML.
    pub fn attribute<'a>(&self, tag: &str, name: &str, value: &'a str) -> Option<Cow<'a, str>> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        match (tag, name) {
            ("a", "href") => {
                // The sanitiser has already removed every scheme that is not allowed.
                let web = Url::parse(value).ok().map(String::from);
                state.address = Some(web.clone().unwrap_or_else(|| value.to_owned()));
                web.map(Cow::from).or_else(|| self.local_link(value))
            }
            // `anchors.rs` puts it after the address.
            ("a", "title") => tooltip(state.address.take(), value),
            (_, "href") => None,
            (_, "src") => state.images.address(&relative_path(value)?).map(Cow::from),
            _ => Some(value.into()),
        }
    }

    fn local_link<'a>(&self, value: &'a str) -> Option<Cow<'a, str>> {
        if value.starts_with('#') {
            return Some(value.into());
        }
        let path = relative_path(value)?;
        if let (Some(at), Some(folder)) = (value.find('#'), &self.folder)
            && folder.is_note(&path, &self.name)
        {
            // A place in this document, which needs no new window.
            return Some(value[at..].into());
        }
        // A missing note is reported on click, because it may be created until then.
        local_path::is_allowed(&path, Kind::Note)
            .then(|| local_url::write(local_url::NOTE, &path).into())
    }
}

/// The address comes first, so that no title can push it out of sight or pass for it.
fn tooltip(address: Option<String>, title: &str) -> Option<Cow<'_, str>> {
    match address {
        Some(address) if title.is_empty() => Some(address.into()),
        Some(address) => Some(format!("{address}\n{title}").into()),
        None => (!title.is_empty()).then(|| title.into()),
    }
}

/// `None` for addresses with a scheme. Others, such as `//host/x`, are left to the path check.
fn relative_path(value: &str) -> Option<String> {
    if Url::parse(value).is_ok() {
        return None;
    }
    Some(local_url::decode_written(value.split(['?', '#']).next()?))
}

/// Says what the sanitiser is going to block: links get their address as a tooltip, and images
/// without a description get theirs, because they would otherwise be invisible.
pub fn describe<'a>(events: impl Iterator<Item = Event<'a>>) -> impl Iterator<Item = Event<'a>> {
    let mut image: Option<CowStr> = None;
    events.flat_map(move |mut event| {
        let description = image
            .take()
            .filter(|_| matches!(event, Event::End(TagEnd::Image)));
        match &mut event {
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) if title.is_empty() && is_blocked(dest_url) => *title = dest_url.clone(),
            Event::Start(Tag::Image { dest_url, .. }) => {
                image = Some(if dest_url.len() > MAX_DESCRIPTION {
                    "Image".into()
                } else {
                    dest_url.clone()
                });
            }
            _ => {}
        }
        description
            .map(Event::Text)
            .into_iter()
            .chain(std::iter::once(event))
    })
}

fn is_blocked(address: &str) -> bool {
    match Url::parse(address) {
        Ok(url) => !SCHEMES.contains(&url.scheme()),
        Err(error) => error != ParseError::RelativeUrlWithoutBase,
    }
}
