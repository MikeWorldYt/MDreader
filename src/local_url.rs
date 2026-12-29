//! Addresses that stand for local files inside the page. `render` writes them and `view`
//! reads them, so both sides share this one definition.

use encoding_rs::WINDOWS_1252;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

pub const IMAGE: &str = "/img";
pub const NOTE: &str = "/note";
pub const DIAGRAM: &str = "/diagram";
/// Links between both ways to show a file. `editor` writes the address of the editor page.
pub const EDITOR: &str = "/edit";
pub const VIEW: &str = "/view";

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
    let path = percent_decode_str(query?.strip_prefix("p=")?);
    Some(path.decode_utf8().ok()?.into_owned())
}

/// The address of a drawn diagram, by its position in the page.
pub fn write_diagram(index: usize) -> String {
    format!("{DIAGRAM}?n={index}")
}

pub fn read_diagram(query: Option<&str>) -> Option<usize> {
    query?.strip_prefix("n=")?.parse().ok()
}

/// The number is different for each page, so a page before it cannot be shown again.
pub fn editor(page: u64) -> String {
    format!("{EDITOR}?n={page}")
}

/// Removes the escapes from an address in a document. The result is not validated.
pub fn decode_written(text: &str) -> String {
    match percent_decode_str(text).decode_utf8() {
        Ok(decoded) => decoded.into_owned(),
        Err(_) => decode_windows_1252(text),
    }
}

/// Old programs escaped names in the encoding of Windows instead of UTF-8.
fn decode_windows_1252(text: &str) -> String {
    let mut parts = text.split('%');
    let mut decoded = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let digits = part
            .get(..2)
            .filter(|digits| digits.bytes().all(|digit| digit.is_ascii_hexdigit()));
        if let Some(byte) = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
            decoded.push_str(&WINDOWS_1252.decode_without_bom_handling(&[byte]).0);
            decoded.push_str(&part[2..]);
        } else {
            decoded.push('%');
            decoded.push_str(part);
        }
    }
    decoded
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

    #[test]
    fn escapes_may_be_utf8_or_windows_1252() {
        for (written, decoded) in [
            ("a%C3%B1o%20%.md", "año %.md"),
            ("ñ/a%F1o%20%80%+a%", "ñ/año €%+a%"),
            ("%F1%2e%2E%5C", "ñ..\\"),
        ] {
            assert_eq!(decode_written(written), decoded);
        }
    }
}
