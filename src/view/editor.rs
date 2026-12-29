//! Reads the text box of the editor. Pages have no scripts, but the program may run its own,
//! and this is the only one. It is written here and never contains text of a document.

use percent_encoding::percent_decode_str;

/// The text box is read-only until this runs: a key pressed while a long text still loads would
/// keep the rest of it out. Returns `false` when nothing has changed since the last time.
const READ: &str = r#"(() => {
  const box = location.href === "{address}" && document.readyState !== "loading"
    && document.querySelector("textarea");
  if (!box) return null;
  box.readOnly = false;
  const text = box.value;
  if (text === box.lastRead) return false;
  const encoded = encodeURIComponent(text.toWellFormed());
  box.lastRead = text;
  return encoded;
})()"#;

/// The key has already moved the focus out of the text box. The command can be undone.
pub const INSERT_TAB: &str = r#"(() => {
  document.querySelector("textarea")?.focus();
  document.execCommand("insertText", false, "\t");
})()"#;

pub fn read_script(address: &str) -> String {
    READ.replace("{address}", address)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Text(String),
    Unchanged,
    /// The page is not the editor, still loads, or has crashed.
    Unavailable,
}

/// The result comes as JSON. The encoding leaves nothing in it that JSON would escape.
pub fn parse(result: &str) -> Reading {
    if result == "false" {
        return Reading::Unchanged;
    }
    let text = result
        .strip_prefix('"')
        .and_then(|result| result.strip_suffix('"'))
        .and_then(|encoded| percent_decode_str(encoded).decode_utf8().ok());
    text.map_or(Reading::Unavailable, |text| {
        Reading::Text(text.into_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_what_the_script_returns() {
        for (result, text) in [
            (r#""""#, ""),
            (r#""false""#, "false"),
            (r#""a%0A%22%5C%25%F0%9F%98%80'""#, "a\n\"\\%😀'"),
        ] {
            assert_eq!(parse(result), Reading::Text(text.to_owned()), "{result}");
        }
        assert_eq!(parse("false"), Reading::Unchanged);
        for result in ["null", "", "\"", r#""%FF""#] {
            assert_eq!(parse(result), Reading::Unavailable, "{result}");
        }
    }

    #[test]
    fn reads_only_the_page_it_was_written_for() {
        let script = read_script("http://mdreader.localhost/edit?n=3");
        assert!(script.contains(r#"location.href === "http://mdreader.localhost/edit?n=3""#));
        assert!(!script.contains("{address}"));
    }
}
