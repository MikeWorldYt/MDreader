//! Addresses that stand for local files inside the page. `render` writes them and `view`
//! reads them, so both sides share this one definition.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

pub const IMAGE: &str = "/img";
pub const NOTE: &str = "/note";

const PATH: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b'.')
    .remove(b'-')
    .remove(b'_');

pub fn write(route: &str, relative: &str) -> String {
    format!("{route}?p={}", utf8_percent_encode(relative, PATH))
}

/// Returns the relative path in the query of an address. It is not validated.
pub fn read(query: Option<&str>) -> Option<String> {
    decode(query?.strip_prefix("p=")?)
}

pub fn decode(text: &str) -> Option<String> {
    Some(percent_decode_str(text).decode_utf8().ok()?.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_survive_the_round_trip() {
        for path in ["../a b/ñ&p=+%20#1.md", "日本.png", ""] {
            let address = write(NOTE, path);
            let query = address.strip_prefix("/note?");
            assert_eq!(read(query).as_deref(), Some(path), "{address}");
        }
        assert_eq!(read(None), None);
        assert_eq!(read(Some("q=a.md")), None);
        assert_eq!(read(Some("p=%FF.md")), None);
    }
}
