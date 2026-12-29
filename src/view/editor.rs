//! Reads the text box of the editor. Pages have no scripts, but the program may run its own:
//! these two. They are written here and never contain text of a document.

use percent_encoding::percent_decode_str;

/// The text box is read-only until this runs: a key pressed while a long text still loads would
/// keep the rest of it out. Locking happens together with reading, so nothing typed later can
/// be lost. The text is left out only if the program has received the same one before.
const READ: &str = r#"(() => {
  const box = location.href === "{address}" && document.readyState !== "loading"
    && document.querySelector("textarea");
  if (!box) return null;
  if (box.lastRead === undefined) {
    box.setSelectionRange({start}, {end});
    box.scrollTop = {scroll};
  }
  box.readOnly = {is_locked};
  const text = box.value;
  const place = [box.selectionStart, box.selectionEnd, Math.round(box.scrollTop)].join();
  if (text === box.lastRead && box.lastQuestion === {received}) return place;
  const encoded = encodeURIComponent(text.toWellFormed());
  box.lastRead = text;
  box.lastQuestion = {question};
  return place + "," + encoded;
})()"#;

/// The key has already moved the focus out of the text box. The command can be undone.
pub const INSERT_TAB: &str = r#"(() => {
  document.querySelector("textarea")?.focus();
  document.execCommand("insertText", false, "\t");
})()"#;

/// Selection and scroll position of the text box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place {
    pub start: u32,
    pub end: u32,
    pub scroll: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Path and query of the editor page.
    pub address: String,
    pub number: u64,
    /// The last question whose text arrived, 0 for none of this page.
    pub received: u64,
    /// Whether nothing more can be typed after the answer.
    pub is_locked: bool,
    /// Where a new page starts.
    pub place: Place,
}

impl Question {
    pub fn script(&self, origin: &str) -> String {
        READ.replace("{address}", &format!("{origin}{}", self.address))
            .replace("{start}", &self.place.start.to_string())
            .replace("{end}", &self.place.end.to_string())
            .replace("{scroll}", &self.place.scroll.to_string())
            .replace("{is_locked}", &self.is_locked.to_string())
            .replace("{received}", &self.received.to_string())
            .replace("{question}", &self.number.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// The text is `None` when it has not changed.
    Editor(Place, Option<String>),
    /// The page is not the editor, still loads, or has crashed.
    Unavailable,
}

/// The result comes as JSON. The encoding leaves nothing in it that JSON would escape.
pub fn parse(result: &str) -> Reading {
    read(result).unwrap_or(Reading::Unavailable)
}

fn read(result: &str) -> Option<Reading> {
    let result = result.strip_prefix('"')?.strip_suffix('"')?;
    let mut parts = result.splitn(4, ',');
    let mut number = || parts.next()?.parse().ok();
    let place = Place {
        start: number()?,
        end: number()?,
        scroll: number()?,
    };
    let text = match parts.next() {
        Some(encoded) => Some(percent_decode_str(encoded).decode_utf8().ok()?.into_owned()),
        None => None,
    };
    Some(Reading::Editor(place, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_what_the_script_returns() {
        let place = Place {
            start: 1,
            end: 20,
            scroll: 300,
        };
        for (result, text) in [
            (r#""1,20,300""#, None),
            (r#""1,20,300,""#, Some("")),
            (
                r#""1,20,300,a%0A%22%5C%25%2C%F0%9F%98%80'""#,
                Some("a\n\"\\%,😀'"),
            ),
        ] {
            let expected = Reading::Editor(place, text.map(str::to_owned));
            assert_eq!(parse(result), expected, "{result}");
        }
        for result in [
            "null",
            "",
            "\"",
            r#""1,20""#,
            r#""1,2,3,%FF""#,
            r#""a,2,3""#,
        ] {
            assert_eq!(parse(result), Reading::Unavailable, "{result}");
        }
    }

    #[test]
    fn the_script_has_no_gaps_left() {
        let question = Question {
            address: "/edit?n=3".to_owned(),
            number: 7,
            received: 6,
            is_locked: true,
            place: Place::default(),
        };
        let script = question.script("http://mdreader.localhost");
        for part in [
            r#"location.href === "http://mdreader.localhost/edit?n=3""#,
            "box.readOnly = true;",
            "box.lastQuestion === 6)",
            "box.lastQuestion = 7;",
            "setSelectionRange(0, 0)",
        ] {
            assert!(script.contains(part), "{part} in {script}");
        }
    }
}
