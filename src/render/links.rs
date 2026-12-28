//! Decides where links and images may point. Local ones get an address that `view`
//! can answer; everything else that is not a web link loses its target.

use std::borrow::Cow;

use url::Url;

use crate::document::local_path::{self, Folder, Kind};
use crate::local_url;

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
