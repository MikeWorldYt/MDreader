//! Turns bytes into text and back. Old Windows programs saved Markdown in other encodings than
//! UTF-8, and such files must open too, and keep their encoding when they are saved.

use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE, WINDOWS_1252};

use super::{LoadError, Notice};

const UTF8_MARK: &[u8] = b"\xEF\xBB\xBF";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charset {
    Utf8,
    /// With a byte order mark, like both kinds of UTF-16.
    MarkedUtf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    pub charset: Charset,
    /// Some bytes had no meaning and became `U+FFFD`.
    pub is_damaged: bool,
}

impl Decoded {
    pub fn notice(&self) -> Option<Notice> {
        if self.is_damaged {
            Some(Notice::Damaged)
        } else {
            self.charset.notice()
        }
    }
}

impl Charset {
    pub fn notice(self) -> Option<Notice> {
        (self == Self::Windows1252).then_some(Notice::NotUtf8)
    }

    /// `None` when reading the bytes again would not give the same text.
    pub fn encode(self, text: &str) -> Option<Vec<u8>> {
        let bytes = match self {
            Self::Utf8 => text.as_bytes().to_vec(),
            Self::MarkedUtf8 => [UTF8_MARK, text.as_bytes()].concat(),
            Self::Utf16Le => utf16(text, u16::to_le_bytes),
            Self::Utf16Be => utf16(text, u16::to_be_bytes),
            Self::Windows1252 => {
                let (bytes, _, has_unknown) = WINDOWS_1252.encode(text);
                if has_unknown {
                    return None;
                }
                bytes.into_owned()
            }
        };
        let again = decode(bytes.clone()).ok()?;
        (!again.is_damaged && again.text == text).then_some(bytes)
    }
}

fn utf16(text: &str, to_bytes: impl Fn(u16) -> [u8; 2]) -> Vec<u8> {
    let marked = std::iter::once(0xFEFF).chain(text.encode_utf16());
    marked.flat_map(to_bytes).collect()
}

pub fn decode(bytes: Vec<u8>) -> Result<Decoded, LoadError> {
    let marked = Encoding::for_bom(&bytes);
    // Every second byte of ordinary UTF-16 text is NUL, so only its mark tells it from binary.
    if marked.is_none_or(|(encoding, _)| encoding == UTF_8) && bytes.contains(&0) {
        return Err(LoadError::NotText);
    }
    if let Some((encoding, mark_length)) = marked {
        let (text, is_damaged) = encoding.decode_without_bom_handling(&bytes[mark_length..]);
        return Ok(Decoded {
            text: text.into_owned(),
            charset: if encoding == UTF_16LE {
                Charset::Utf16Le
            } else if encoding == UTF_16BE {
                Charset::Utf16Be
            } else {
                Charset::MarkedUtf8
            },
            is_damaged,
        });
    }
    let (text, charset) = match String::from_utf8(bytes) {
        Ok(text) => (text, Charset::Utf8),
        Err(error) => {
            let (text, _) = WINDOWS_1252.decode_without_bom_handling(error.as_bytes());
            (text.into_owned(), Charset::Windows1252)
        }
    };
    Ok(Decoded {
        text,
        charset,
        is_damaged: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Charset; 5] = [
        Charset::Utf8,
        Charset::MarkedUtf8,
        Charset::Utf16Le,
        Charset::Utf16Be,
        Charset::Windows1252,
    ];

    fn assert_decoded(bytes: &[u8], text: &str, charset: Charset, notice: Option<Notice>) {
        let decoded = decode(bytes.to_vec()).expect("is text");
        assert_eq!((decoded.text.as_str(), decoded.charset), (text, charset));
        assert_eq!(decoded.notice(), notice);
    }

    #[test]
    fn reads_every_supported_encoding() {
        assert_decoded("é €".as_bytes(), "é €", Charset::Utf8, None);
        assert_decoded(b"\xEF\xBB\xBFa", "a", Charset::MarkedUtf8, None);
        assert_decoded(b"\xFF\xFEa\0\xE9\0", "aé", Charset::Utf16Le, None);
        assert_decoded(b"\xFE\xFF\0a\0\xE9", "aé", Charset::Utf16Be, None);
        assert_decoded(
            b"caf\xE9 \x80",
            "café €",
            Charset::Windows1252,
            Some(Notice::NotUtf8),
        );
        assert_decoded(b"", "", Charset::Utf8, None);
    }

    #[test]
    fn says_when_marked_text_is_damaged() {
        let damaged = Some(Notice::Damaged);
        assert_decoded(
            b"\xEF\xBB\xBFa\xE9",
            "a\u{fffd}",
            Charset::MarkedUtf8,
            damaged,
        );
        assert_decoded(b"\xFF\xFEa\0\0", "a\u{fffd}", Charset::Utf16Le, damaged);
    }

    #[test]
    fn refuses_binary_files() {
        assert_eq!(decode(b"MZ\x90\0".to_vec()), Err(LoadError::NotText));
        assert_eq!(decode(b"\xEF\xBB\xBFa\0".to_vec()), Err(LoadError::NotText));
    }

    #[test]
    fn writes_what_it_reads() {
        for charset in ALL {
            for text in ["", "plain", "café € “x”\n"] {
                let bytes = charset.encode(text).expect("can hold the text");
                let decoded = decode(bytes).expect("is text");
                assert_eq!(decoded.text, text, "{charset:?}");
                // Without other characters it is also UTF-8.
                let is_ascii = charset == Charset::Windows1252 && text.is_ascii();
                assert!(decoded.charset == charset || is_ascii, "{charset:?}");
            }
        }
        // No byte of Windows-1252 is lost.
        let all: Vec<u8> = (1..=255).collect();
        let decoded = decode(all.clone()).expect("is text");
        assert_eq!(decoded.charset.encode(&decoded.text), Some(all));
    }

    #[test]
    fn refuses_text_that_would_change() {
        for text in ["日本", "😀", "\u{fffd}"] {
            assert_eq!(Charset::Windows1252.encode(text), None, "{text}");
            for charset in &ALL[..4] {
                assert!(charset.encode(text).is_some(), "{charset:?} {text}");
            }
        }
        // These bytes would be read as the UTF-8 for "é".
        assert_eq!(Charset::Windows1252.encode("Ã©"), None);
        // A mark that is not one, and binary content.
        assert_eq!(Charset::Utf8.encode("\u{feff}a"), None);
        assert_eq!(Charset::MarkedUtf8.encode("a\0"), None);
    }
}
