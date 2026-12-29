//! Decides what each navigation may do. Everything not listed here is denied.

use url::Url;

use crate::local_url;
use crate::shell::WEB_SCHEMES;

const HOST: &str = "mdreader.localhost";
const ORIGIN: &str = "http://mdreader.localhost";

/// What the window shows when a link is clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The empty or the error screen, the only pages that may open the file picker.
    Screen,
    Document,
    /// The document before the current file, whose links would lead to the wrong notes.
    OldDocument,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    OpenFile,
    /// The relative path in the link. It is not validated yet.
    OpenNote(String),
    OpenWeb(Url),
    Deny,
}

pub fn decide(url: &str, shown: Shown) -> Decision {
    let Ok(url) = Url::parse(url) else {
        return Decision::Deny;
    };
    if url.host_str() != Some(HOST) {
        return if WEB_SCHEMES.contains(&url.scheme()) {
            Decision::OpenWeb(url)
        } else {
            Decision::Deny
        };
    }
    // The origin ignores credentials, so they are refused separately.
    let trusted = url.origin().ascii_serialization() == ORIGIN
        && url.username().is_empty()
        && url.password().is_none();
    if !trusted {
        return Decision::Deny;
    }
    match (shown, url.path(), url.query()) {
        // An anchor of the old page: allowing it could stop the new page from loading.
        (Shown::OldDocument, "/", None) if url.fragment().is_some() => Decision::Deny,
        (_, "/", None) => Decision::Allow,
        (Shown::Screen, "/open", None) => Decision::OpenFile,
        (Shown::Document, local_url::NOTE, query) => {
            local_url::read(query).map_or(Decision::Deny, Decision::OpenNote)
        }
        _ => Decision::Deny,
    }
}
