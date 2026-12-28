//! Separates the YAML block at the top of a file, which is data about the document, not text.
//! The parser's own option is not used, because it accepts such blocks anywhere in a file.

use super::page::escape;

/// Returns the YAML without its delimiters, and the rest of the text.
pub fn split(text: &str) -> (Option<&str>, &str) {
    let mut lines = text.split_inclusive('\n');
    let opening = lines.next().unwrap_or_default();
    if opening.trim_end() != "---" {
        return (None, text);
    }
    let start = opening.len();
    let mut end = start;
    for line in lines {
        if matches!(line.trim_end(), "---" | "...") {
            return match text[start..end].trim() {
                "" => (None, text),
                _ => (Some(&text[start..end]), &text[end + line.len()..]),
            };
        }
        // Two horizontal rules with text between them are not front matter.
        if end == start && line.trim().is_empty() {
            break;
        }
        end += line.len();
    }
    (None, text)
}

pub fn section(yaml: &str) -> String {
    format!(
        "<details class=\"metadata\">\n<summary>Metadata</summary>\n\
         <pre><code>{}</code></pre>\n</details>\n",
        escape(yaml)
    )
}
