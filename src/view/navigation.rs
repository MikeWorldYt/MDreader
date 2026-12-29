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
    /// A document with text that is not saved.
    Unsaved,
    Editor,
    /// The page before the one that is loading. Its links would lead to the wrong notes, and
    /// following an anchor could stop the new page.
    OldPage,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    OpenFile,
    /// Reading the file again would lose text.
    Reload,
    ToggleEditor,
    /// The relative path in the link. It is not validated yet.
    OpenNote(String),
    OpenWeb(Url),
    Deny,
}

/// Loads started by the program itself are not decided here.
pub fn decide(url: &str, shown: Shown) -> Decision {
    let Ok(url) = Url::parse(url) else {
        return Decision::Deny;
    };
    if url.host_str() != Some(HOST) {
        // The editor has no such links, so this would be something dropped on it.
        return if WEB_SCHEMES.contains(&url.scheme()) && shown != Shown::Editor {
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
    use Shown::{Document, Editor, OldPage, Screen, Unsaved};
    match (shown, url.path(), url.query()) {
        (OldPage, ..) => Decision::Deny,
        (Editor, local_url::VIEW, None) => Decision::ToggleEditor,
        (Editor, local_url::EDITOR, Some(_)) => Decision::Reload,
        (Editor, ..) => Decision::Deny,
        (Unsaved, "/", None) if url.fragment().is_none() => Decision::Reload,
        (_, "/", None) => Decision::Allow,
        (Screen, "/open", None) => Decision::OpenFile,
        (Document | Unsaved, local_url::EDITOR, None) => Decision::ToggleEditor,
        (Document | Unsaved, local_url::NOTE, query) => {
            local_url::read(query).map_or(Decision::Deny, Decision::OpenNote)
        }
        _ => Decision::Deny,
    }
}
