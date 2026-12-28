//! Turns bytes into text. Old Windows programs saved Markdown in other encodings than UTF-8,
//! and such files must open too.

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};

use super::{LoadError, Notice};

pub fn decode(bytes: Vec<u8>) -> Result<(String, Option<Notice>), LoadError> {
    let marked = Encoding::for_bom(&bytes);
    // Every second byte of ordinary UTF-16 text is NUL, so only its mark tells it from binary.
    if marked.is_none_or(|(encoding, _)| encoding == UTF_8) && bytes.contains(&0) {
        return Err(LoadError::NotText);
    }
    if let Some((encoding, mark_length)) = marked {
        let (text, is_damaged) = encoding.decode_without_bom_handling(&bytes[mark_length..]);
        return Ok((text.into_owned(), is_damaged.then_some(Notice::Damaged)));
    }
    Ok(match String::from_utf8(bytes) {
        Ok(text) => (text, None),
        Err(error) => {
            let (text, _) = WINDOWS_1252.decode_without_bom_handling(error.as_bytes());
            (text.into_owned(), Some(Notice::NotUtf8))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(bytes: &[u8]) -> Result<(String, Option<Notice>), LoadError> {
        decode(bytes.to_vec())
    }

    fn text(text: &str, notice: Option<Notice>) -> Result<(String, Option<Notice>), LoadError> {
        Ok((text.to_owned(), notice))
    }

    #[test]
    fn reads_every_supported_encoding() {
        assert_eq!(decoded("é €".as_bytes()), text("é €", None));
        assert_eq!(decoded(b"\xEF\xBB\xBFa"), text("a", None));
        assert_eq!(decoded(b"\xFF\xFEa\0\xE9\0"), text("aé", None));
        assert_eq!(decoded(b"\xFE\xFF\0a\0\xE9"), text("aé", None));
        assert_eq!(
            decoded(b"caf\xE9 \x80"),
            text("café €", Some(Notice::NotUtf8))
        );
        assert_eq!(decoded(b""), text("", None));
    }

    #[test]
    fn says_when_marked_text_is_damaged() {
        let damaged = Some(Notice::Damaged);
        assert_eq!(decoded(b"\xEF\xBB\xBFa\xE9"), text("a\u{fffd}", damaged));
        assert_eq!(decoded(b"\xFF\xFEa\0\0"), text("a\u{fffd}", damaged));
    }

    #[test]
    fn refuses_binary_files() {
        assert_eq!(decoded(b"MZ\x90\0"), Err(LoadError::NotText));
        assert_eq!(decoded(b"\xEF\xBB\xBFa\0"), Err(LoadError::NotText));
    }
}
