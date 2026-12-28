//! Rewrites raw `<a>` tags, because the sanitiser can only keep or remove an attribute, not
//! rename or add one. Runs before it, so nothing here has to be safe.

use super::tags::{Token, tokens};

/// Attributes that survive the sanitiser. `links.rs` needs `href` before `title`. `class` is
/// last because removing an attribute moves the last one to its place.
const KEPT: &[&str] = &["id", "href", "title", "hreflang", "lang", "class"];

/// `html` must already be balanced.
pub fn complete(html: &str) -> String {
    let mut output = String::with_capacity(html.len());
    let mut open_anchors = 0_usize;
    for token in tokens(html) {
        match token {
            Token::Start { name, source } if name == "a" => {
                open_anchors += 1;
                push_anchor(&mut output, source);
            }
            Token::Start { name, source } if open_anchors > 0 => {
                push_without_title(&mut output, &name, source);
            }
            Token::End { name, source } => {
                open_anchors = open_anchors.saturating_sub(usize::from(name == "a"));
                output.push_str(source);
            }
            Token::Text(source) | Token::Start { source, .. } => output.push_str(source),
            Token::Dropped { .. } => {}
        }
    }
    output
}

/// The tooltip of an element inside a link would hide the one that shows the address.
fn push_without_title(output: &mut String, name: &str, source: &str) {
    let attributes = attributes(name, source);
    if attributes.iter().all(|(name, _)| name != "title") {
        output.push_str(source);
        return;
    }
    output.push('<');
    output.push_str(name);
    for (name, value) in attributes {
        // The sanitiser keeps no attribute with another kind of name.
        if name != "title" && name.bytes().all(|byte| byte.is_ascii_lowercase()) {
            push_attribute(output, &name, value);
        }
    }
    output.push('>');
}

fn push_anchor(output: &mut String, source: &str) {
    let attributes = attributes("a", source);
    let value_of = |name: &str| {
        // HTML ignores repeated attributes.
        let found = attributes.iter().find(|(found, _)| found == name);
        found.map(|&(_, value)| value)
    };
    output.push_str("<a");
    for &name in KEPT {
        let value = match name {
            // The old way to mark a place in a page.
            "id" => value_of("id").or_else(|| value_of("name")),
            // `links.rs` fills it in.
            "title" => value_of(name).or_else(|| value_of("href").map(|_| "")),
            _ => value_of(name),
        };
        if let Some(value) = value {
            push_attribute(output, name, value);
        }
    }
    output.push('>');
}

fn push_attribute(output: &mut String, name: &str, value: &str) {
    output.push(' ');
    output.push_str(name);
    output.push_str("=\"");
    output.push_str(&value.replace('"', "&quot;"));
    output.push('"');
}

/// Lowercase names and values as written, from the source of a tag with this name.
fn attributes<'a>(tag: &str, source: &'a str) -> Vec<(String, &'a str)> {
    let is_space = |c: char| c.is_ascii_whitespace();
    let mut attributes = Vec::new();
    let mut rest = &source["<".len() + tag.len()..source.len() - ">".len()];
    loop {
        rest = rest.trim_start_matches(|c| is_space(c) || c == '/');
        let Some(first) = rest.chars().next() else {
            return attributes;
        };
        // A `=` in the first place is part of the name.
        let name_end = rest[first.len_utf8()..]
            .find(|c| is_space(c) || matches!(c, '/' | '='))
            .map_or(rest.len(), |at| at + first.len_utf8());
        let (name, after) = rest.split_at(name_end);
        rest = after.trim_start_matches(is_space);
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start_matches(is_space);
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
            (value, rest) = match quote {
                Some(quote) => after[1..].split_once(quote).unwrap_or((&after[1..], "")),
                None => after.split_at(after.find(is_space).unwrap_or(after.len())),
            };
        }
        attributes.push((name.to_ascii_lowercase(), value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_are_read_like_html_does() {
        for (source, expected) in [
            ("<a>", vec![]),
            ("<a/>", vec![]),
            ("<A HREF=x/>", vec![("href", "x/")]),
            (
                "<a href = \"a>b\"id='c \"d\"'\n name=é lang>",
                vec![
                    ("href", "a>b"),
                    ("id", "c \"d\""),
                    ("name", "é"),
                    ("lang", ""),
                ],
            ),
            (
                "<a =x=1 / é=\"\" b/c=2>",
                vec![("=x", "1"), ("é", ""), ("b", ""), ("c", "2")],
            ),
        ] {
            let found = attributes("a", source);
            let found: Vec<_> = found
                .iter()
                .map(|(name, value)| (&**name, *value))
                .collect();
            assert_eq!(found, expected, "{source}");
        }
    }
}
