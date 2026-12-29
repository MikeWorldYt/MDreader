//! Finds HTML blocks that may contain blank lines, such as comments and `<pre>`. The parser
//! does not look for fences inside them, so a generated fence would be shown as text.

use super::container::Container;

const TAGS: &[(&str, &str)] = &[
    ("pre", "</pre>"),
    ("script", "</script>"),
    ("style", "</style>"),
    ("textarea", "</textarea>"),
];
const DECLARATIONS: &[(&str, &str)] = &[("!--", "-->"), ("?", "?>"), ("![CDATA[", "]]>")];

/// Index after the block that starts at `start`, by the parser's own rules: without its
/// end text, the block goes on to the end of its quote or list item, or of the file.
pub fn block_end(lines: &[&str], start: usize) -> Option<usize> {
    let (container, content) = Container::of(lines[start])?;
    let end_text = end_text(content.strip_prefix('<')?)?;
    for (index, line) in lines.iter().enumerate().skip(start) {
        if index > start && container.ended_before(line) {
            return Some(index);
        }
        if line.contains(end_text) {
            return Some(index + 1);
        }
    }
    Some(lines.len())
}

fn end_text(after_bracket: &str) -> Option<&'static str> {
    let name_length = after_bracket
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(after_bracket.len());
    let (name, rest) = after_bracket.split_at(name_length);
    if rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_whitespace() || c == '>') {
        let tag = TAGS.iter().find(|(tag, _)| name.eq_ignore_ascii_case(tag));
        return tag.map(|&(_, end)| end);
    }
    let declaration = DECLARATIONS
        .iter()
        .find(|(start, _)| after_bracket.starts_with(start));
    let is_doctype = after_bracket
        .strip_prefix('!')
        .is_some_and(|name| name.starts_with(|c: char| c.is_ascii_alphabetic()));
    declaration
        .map(|&(_, end)| end)
        .or(is_doctype.then_some(">"))
}
