//! Line endings. A text box only knows `\n`, so the kind the file uses is kept aside.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineEnding {
    CrLf,
    Lf,
    Cr,
}

impl LineEnding {
    /// For files without any.
    const USUAL: Self = if cfg!(windows) { Self::CrLf } else { Self::Lf };

    /// `text` must have only `\n`.
    pub fn apply(self, text: &str) -> String {
        match self {
            Self::CrLf => text.replace('\n', "\r\n"),
            Self::Lf => text.to_owned(),
            Self::Cr => text.replace('\n', "\r"),
        }
    }
}

impl fmt::Display for LineEnding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CrLf => "Windows (CRLF)",
            Self::Lf => "Unix (LF)",
            Self::Cr => "old Mac (CR)",
        })
    }
}

pub struct Split {
    /// With `\n` only.
    pub text: String,
    /// The most frequent kind.
    pub ending: LineEnding,
    pub is_mixed: bool,
}

pub fn split(text: &str) -> Split {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    let cr = text.matches('\r').count() - crlf;
    let mut counts = [
        (LineEnding::CrLf, crlf),
        (LineEnding::Lf, lf),
        (LineEnding::Cr, cr),
    ];
    counts.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    Split {
        text: text.replace("\r\n", "\n").replace('\r', "\n"),
        ending: match counts[0] {
            (_, 0) => LineEnding::USUAL,
            (ending, _) => ending,
        },
        is_mixed: counts[1].1 > 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_kind_of_the_file() {
        for (text, ending) in [
            ("a\r\nb\r\n", LineEnding::CrLf),
            ("a\nb\n", LineEnding::Lf),
            ("a\rb\r", LineEnding::Cr),
            ("ab", LineEnding::USUAL),
        ] {
            let split = split(text);
            assert_eq!(split.ending, ending);
            assert!(!split.is_mixed && !split.text.contains('\r'));
            assert_eq!(ending.apply(&split.text), text);
        }
    }

    #[test]
    fn notices_mixed_kinds() {
        for (text, ending) in [
            ("a\r\nb\r\nc\n", LineEnding::CrLf),
            ("a\nb\nc\r\n", LineEnding::Lf),
            ("a\nb\rc\n", LineEnding::Lf),
        ] {
            let split = split(text);
            assert_eq!((split.ending, split.is_mixed), (ending, true));
            assert_eq!(
                split.text.matches('\n').count(),
                text.lines().count().max(3)
            );
        }
    }
}
