//! Decides where links and images may point, and says where they do. Local ones get an
//! address that `view` can answer; everything else that is not a web link loses its target.

use std::borrow::Cow;

use pulldown_cmark::{CowStr, Event, Tag, TagEnd};
use url::Url;

use crate::document::local_path::{self, Folder, Kind};
use crate::local_url;

/// An embedded image is its own address, which can be megabytes long.
const MAX_DESCRIPTION: usize = 200;

/// Runs on every attribute that is left after sanitising, so it also covers raw HTML.
/// Without a folder no local image can be found.
pub fn rewrite<'a>(
    folder: Option<&Folder>,
    attribute: &str,
    value: &'a str,
) -> Option<Cow<'a, str>> {
    match attribute {
        "href" => link(value),
        "src" => {
            let path = relative_path(value)?;
            folder?.find(&path, Kind::Image)?;
            Some(local_url::write(local_url::IMAGE, &path).into())
        }
        _ => Some(value.into()),
    }
}

fn link(value: &str) -> Option<Cow<'_, str>> {
    // The sanitiser has already removed every scheme that is not allowed.
    if value.starts_with('#') || Url::parse(value).is_ok() {
        return Some(value.into());
    }
    let path = relative_path(value)?;
    // A missing note is reported on click, because it may be created until then.
    local_path::is_allowed(&path, Kind::Note)
        .then(|| local_url::write(local_url::NOTE, &path).into())
}

/// `None` for addresses with a scheme. Others, such as `//host/x`, are left to the path check.
fn relative_path(value: &str) -> Option<String> {
    if Url::parse(value).is_ok() {
        return None;
    }
    local_url::decode(value.split(['?', '#']).next()?)
}

/// The window has no status bar, so links show their address as a tooltip. Images without a
/// description get their address, because a blocked one would otherwise be invisible.
pub fn describe<'a>(events: impl Iterator<Item = Event<'a>>) -> impl Iterator<Item = Event<'a>> {
    let mut image: Option<CowStr> = None;
    events.flat_map(move |mut event| {
        let description = image
            .take()
            .filter(|_| matches!(event, Event::End(TagEnd::Image)));
        match &mut event {
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) if title.is_empty() => *title = dest_url.clone(),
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
