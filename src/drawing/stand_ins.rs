//! Hides characters from the Mermaid library that it would read as syntax: an apostrophe opens
//! a string for it, and it does not know escapes such as `#quot;`.

use std::ops::RangeInclusive;

/// Private use characters: the code of the hidden character plus the first of them.
const FIRST: u32 = 0xe000;
const RANGE: RangeInclusive<char> = '\u{e000}'..='\u{e07f}';

const NAMES: &[(&str, char)] = &[
    ("amp", '&'),
    ("apos", '\''),
    ("colon", ':'),
    ("comma", ','),
    ("gt", '>'),
    ("lpar", '('),
    ("lt", '<'),
    ("nbsp", '\u{a0}'),
    ("num", '#'),
    ("quot", '"'),
    ("rpar", ')'),
    ("semi", ';'),
];

/// `None` when the source has an unknown escape, or already uses the stand-ins.
pub fn hide(source: &str) -> Option<String> {
    if source.contains(|c| RANGE.contains(&c)) {
        return None;
    }
    // The library knows only the short form.
    let source = source.replace("<br />", "<br/>").replace("<br>", "<br/>");
    let mut output = String::with_capacity(source.len());
    for line in source.split_inclusive('\n') {
        let start = line.trim_start();
        // Colors such as `#333;` look like an escape. In comments and settings it means nothing.
        if ["%%", "style ", "classDef ", "linkStyle "]
            .iter()
            .any(|word| start.starts_with(word))
        {
            output.push_str(line);
        } else {
            hide_line(line, &mut output)?;
        }
    }
    Some(output)
}

fn hide_line(line: &str, output: &mut String) -> Option<()> {
    let mut rest = line;
    while let Some(at) = rest.find(['\'', '#', '&']) {
        let (before, from) = rest.split_at(at);
        output.push_str(before);
        let (c, length) = if from.starts_with('\'') {
            (Some('\''), 1)
        } else {
            escape(from)?
        };
        match c {
            Some(c) if c.is_ascii() && !c.is_ascii_alphanumeric() => {
                output.push(char::from_u32(FIRST + c as u32)?);
            }
            Some(c) => output.push(c),
            None => output.push_str(&from[..length]),
        }
        rest = &from[length..];
    }
    output.push_str(rest);
    Some(())
}

/// The character and length of the escape `text` starts with. Only the sign when it is none.
fn escape(text: &str) -> Option<(Option<char>, usize)> {
    let body = text.strip_prefix("&#").unwrap_or(&text[1..]);
    let is_number = text.starts_with("&#") || text.starts_with('#');
    let length = body
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(body.len());
    let name = &body[..length];
    if name.is_empty() || !body[length..].starts_with(';') {
        return Some((None, 1));
    }
    let known = NAMES.iter().find(|(known, _)| *known == name);
    let c = if is_number && name.bytes().all(|b| b.is_ascii_digit()) {
        let c = char::from_u32(name.parse().ok()?)?;
        Some(c).filter(|c| !c.is_control() && !RANGE.contains(c))?
    } else if let Some((_, c)) = known {
        *c
    } else if text.starts_with('&') {
        // `A & B & C;` is a list of nodes.
        return Some((None, 1));
    } else {
        return None;
    };
    Some((Some(c), text.len() - body.len() + length + 1))
}

/// Puts the hidden characters in the SVG, escaped where they need it.
pub fn show(svg: &str) -> String {
    let mut output = String::with_capacity(svg.len());
    for c in svg.chars() {
        let hidden = Some(c)
            .filter(|c| RANGE.contains(c))
            .and_then(|c| char::from_u32(c as u32 - FIRST));
        match hidden {
            Some('&') => output.push_str("&amp;"),
            Some('<') => output.push_str("&lt;"),
            Some('>') => output.push_str("&gt;"),
            Some('"') => output.push_str("&quot;"),
            Some(hidden) => output.push(hidden),
            None => output.push(c),
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_characters_come_back_escaped() {
        for (source, expected) in [
            ("A[Don't]", "A[Don't]"),
            ("#quot;a#quot; #35; &lt;b&gt;", "&quot;a&quot; # &lt;b&gt;"),
            ("&#38;amp; #9829;", "&amp;amp; ♥"),
            ("A & B&C;", "A & B&C;"),
            ("#5 # a#b", "#5 # a#b"),
        ] {
            let hidden = hide(source).expect("known escapes");
            assert!(!hidden.contains(['\'', '"', '<']), "{hidden}");
            assert_eq!(show(&hidden), expected);
        }
    }

    #[test]
    fn colors_and_settings_are_left_alone() {
        let source = "%%{init: {'theme': 'base'}}%%\n  style A fill:#333;\nclassDef a fill:#abc;";
        assert_eq!(hide(source).as_deref(), Some(source));
    }

    #[test]
    fn unknown_escapes_are_refused() {
        for source in ["#nope;", "#0;", "#99999999999;", "#57344;", "\u{e027}"] {
            assert_eq!(hide(source), None, "{source}");
        }
    }
}
