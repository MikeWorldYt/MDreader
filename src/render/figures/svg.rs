//! Checks the SVG of a diagram. The Mermaid library copies styles without escaping, so a
//! diagram can bring any markup with it. Nothing is repaired: one doubt refuses the diagram.

use std::collections::HashSet;

use crate::render::tags::{Token, tokens};

/// Larger ones are unreadable, and slow to paint.
const MAX_SIZE: f32 = 50_000.0;
const TAGS: &[&str] = &[
    "circle",
    "defs",
    "ellipse",
    "g",
    "image",
    "line",
    "lineargradient",
    "marker",
    "path",
    "polygon",
    "polyline",
    "rect",
    "stop",
    "svg",
    "symbol",
    "text",
    "tspan",
];
/// The icon in C4 diagrams, which is part of the library.
const ICON: &str = "data:image/png;base64,";

/// Width and height of the diagram. `None` when it is not well-formed, or has anything that
/// could load, link or run something.
pub fn check(svg: &str) -> Option<(f32, f32)> {
    if svg.contains(|c: char| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
        || svg.contains(['\u{fffe}', '\u{ffff}'])
        || !has_valid_entities(svg)
    {
        return None;
    }
    let mut size = None;
    let mut open = Vec::new();
    let mut tokens = tokens(svg);
    for token in tokens.by_ref() {
        match token {
            // The reader gives this for a `<` that starts no tag.
            Token::Text("&lt;") if !open.is_empty() => return None,
            Token::Text(text) if open.is_empty() && !text.trim().is_empty() => return None,
            Token::Text(_) => {}
            Token::Dropped { .. } => return None,
            Token::Start { name, source } => {
                // Only the first element may be, and must be, an <svg>.
                if !TAGS.contains(&name.as_str()) || (name == "svg") != size.is_none() {
                    return None;
                }
                let attributes = attributes(source)?;
                if name == "svg" {
                    size = Some(view_size(&attributes)?);
                } else if open.is_empty() {
                    return None;
                }
                if !source.ends_with("/>") {
                    // As written, because names in SVG are case-sensitive.
                    open.push(&source[1..=name.len()]);
                }
            }
            Token::End { source, .. } => {
                if open.pop() != Some(&source[2..source.len() - 1]) {
                    return None;
                }
            }
        }
    }
    size.filter(|_| open.is_empty() && tokens.rest().is_empty())
}

fn has_valid_entities(svg: &str) -> bool {
    svg.split('&').skip(1).all(|rest| {
        ["amp;", "lt;", "gt;", "quot;", "apos;"]
            .iter()
            .any(|entity| rest.starts_with(entity))
    })
}

/// Names and values. `None` when they are not well-formed or not safe.
fn attributes(tag: &str) -> Option<Vec<(&str, &str)>> {
    let content = tag.strip_prefix('<')?.strip_suffix('>')?;
    let content = content.strip_suffix('/').unwrap_or(content);
    let name_end = content.find(|c: char| c.is_ascii_whitespace());
    let mut rest = &content[name_end.unwrap_or(content.len())..];
    let mut attributes = Vec::new();
    let mut names = HashSet::new();
    while !rest.trim_start().is_empty() {
        let written = rest.trim_start();
        let (name, after) = written.split_once("=\"")?;
        let (value, after) = after.split_once('"')?;
        let is_name = !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b':'));
        // Without a space before it, the name belongs to the attribute before.
        if written.len() == rest.len() || !is_name || !names.insert(name) || !is_safe(name, value) {
            return None;
        }
        attributes.push((name, value));
        rest = after;
    }
    Some(attributes)
}

fn is_safe(name: &str, value: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if name.starts_with("on") || value.contains('<') {
        return false;
    }
    if name.ends_with("href") {
        return value.starts_with(ICON);
    }
    let value = value.to_ascii_lowercase();
    // A backslash could hide the word `url`. The renderer never writes one.
    let is_label = name.starts_with("data-") || name == "id";
    is_label
        || !value.contains(['\\', '@'])
            && value
                .split("url(")
                .skip(1)
                .all(|target| target.starts_with('#'))
}

fn view_size(attributes: &[(&str, &str)]) -> Option<(f32, f32)> {
    let (_, view) = attributes.iter().find(|(name, _)| *name == "viewBox")?;
    let numbers: Vec<f32> = view
        .split_ascii_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match numbers[..] {
        [_, _, width, height] => {
            let is_valid = |side: f32| (1.0..=MAX_SIZE).contains(&side);
            (is_valid(width) && is_valid(height)).then_some((width, height))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_content(content: &str) -> Option<(f32, f32)> {
        check(&format!(
            "<svg xmlns=\"x\" viewBox=\"0 0 20 10.5\">{content}</svg>"
        ))
    }

    #[test]
    fn drawings_are_accepted() {
        for content in [
            "",
            "<g class=\"a\"><path d=\"M 0 0\" marker-end=\"url(#a-0)\" /></g>",
            "<text x=\"1\">a &lt;b&gt; &amp; url(x) \"c\" onclick=1<tspan>ñ</tspan></text>",
            "<rect data-label=\"a@b\\c\" id=\"url(a)\"/>",
            "<image xlink:href=\"data:image/png;base64,AAAA\"/>",
        ] {
            assert_eq!(check_content(content), Some((20.0, 10.5)), "{content}");
        }
    }

    #[test]
    fn anything_active_or_broken_is_refused() {
        for content in [
            "<script>alert(1)</script>",
            "<style>*{}</style>",
            "<foreignObject></foreignObject>",
            "<a href=\"https://evil.example/\"></a>",
            "<use href=\"#a\"/>",
            "<image href=\"https://evil.example/\"/>",
            "<image href=\"data:image/svg+xml,x\"/>",
            "<rect onclick=\"a\"/>",
            "<rect fill=\"url(https://evil.example/)\"/>",
            "<rect fill=\"URL( #a)\"/>",
            "<rect fill=\"\\75rl(//evil)\"/>",
            "<rect style=\"@import 'a'\"/>",
            "<rect fill=\"\"\"/>",
            "<rect fill=\"a\"x=\"1\"/>",
            "<rect x=\"1\" x=\"2\"/>",
            "<rect x=1/>",
            "<rect x='1'/>",
            "<rect hidden/>",
            "<g><rect></g>",
            "</g>",
            "<!-- a -->",
            "<![CDATA[a]]>",
            "<?a?>",
            "<svg viewBox=\"0 0 1 1\"></svg>",
            "a & b",
            "&nbsp;",
            "a < b",
            "\u{1}",
            "<rect",
        ] {
            assert_eq!(check_content(content), None, "{content}");
        }
        assert_eq!(check("<svg viewBox=\"0 0 1 1\"/><rect/>"), None);
        assert_eq!(check("a<svg viewBox=\"0 0 1 1\"/>"), None);
        assert_eq!(check(""), None);
    }

    #[test]
    fn impossible_sizes_are_refused() {
        for view in [
            "0 0 NaN 1",
            "0 0 inf 1",
            "0 0 1e9 1",
            "0 0 0 0",
            "0 0 1",
            "",
        ] {
            assert_eq!(check(&format!("<svg viewBox=\"{view}\"/>")), None, "{view}");
        }
    }
}
