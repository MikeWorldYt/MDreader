//! Decides what each navigation may do. Everything not listed here is denied.

use url::Url;

const ORIGIN: &str = "http://mdreader.localhost";

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    OpenFile,
    Deny,
}

/// `no_file` limits the picker to the empty screen, so a document cannot trigger it.
pub fn decide(url: &str, no_file: bool) -> Decision {
    let Ok(url) = Url::parse(url) else {
        return Decision::Deny;
    };
    // The origin ignores credentials, so they are refused separately.
    let trusted = url.origin().ascii_serialization() == ORIGIN
        && url.username().is_empty()
        && url.password().is_none();
    match (trusted, url.path(), url.query()) {
        (true, "/", None) => Decision::Allow,
        (true, "/open", None) if no_file => Decision::OpenFile,
        _ => Decision::Deny,
    }
}
