//! Decides what each navigation may do. Everything not listed here is denied.

use url::Url;

use crate::local_url;
use crate::shell::WEB_SCHEMES;

const HOST: &str = "mdreader.localhost";
const ORIGIN: &str = "http://mdreader.localhost";

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    OpenFile,
    /// The relative path in the link. It is not validated yet.
    OpenNote(String),
    OpenWeb(Url),
    Deny,
}

/// `no_file` limits the picker to the empty screen, so a document cannot trigger it.
pub fn decide(url: &str, no_file: bool) -> Decision {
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
    match (trusted, url.path(), url.query()) {
        (true, "/", None) => Decision::Allow,
        (true, "/open", None) if no_file => Decision::OpenFile,
        (true, local_url::NOTE, query) if !no_file => {
            local_url::read(query).map_or(Decision::Deny, Decision::OpenNote)
        }
        _ => Decision::Deny,
    }
}
