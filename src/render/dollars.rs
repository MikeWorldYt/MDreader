//! Decides which dollar signs mark a formula. The parser accepts nearly any two of them, so
//! prices such as $5/$10 would become formulas and lose their formatting.

use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};

use super::markdown::OPTIONS;

/// Currency signs the parser treats like a dollar in every way except for formulas.
const STAND_INS: [char; 3] = ['\u{fe69}', '\u{ff04}', '\u{20b0}'];

pub struct Marked {
    /// The source, with a stand-in for each dollar sign that is only text.
    pub text: String,
    stand_in: char,
}

impl Marked {
    pub fn restore(&self, html: &str) -> String {
        html.replace(self.stand_in, "$")
    }
}

/// `None` when the text has no dollar sign, or already uses every stand-in.
pub fn mark(text: &str) -> Option<Marked> {
    if !text.contains('$') {
        return None;
    }
    let stand_in = STAND_INS.into_iter().find(|&c| !text.contains(c))?;
    let mut marked = String::with_capacity(text.len() + 64);
    let mut copied = 0;
    for paragraph in paragraphs(text) {
        for at in plain_dollars(text, &paragraph) {
            marked.push_str(&text[copied..at]);
            marked.push(stand_in);
            copied = at + 1;
        }
    }
    marked.push_str(&text[copied..]);
    Some(Marked {
        text: marked,
        stand_in,
    })
}

/// One or two adjacent dollar signs, or a longer run, which never marks a formula.
type Dollars = Range<usize>;

/// The unescaped dollar signs in the text of each paragraph, heading or table cell.
fn paragraphs(text: &str) -> Vec<Vec<Dollars>> {
    let mut paragraphs: Vec<Vec<Dollars>> = vec![Vec::new()];
    let mut is_code = false;
    let mut is_address = false;
    for (event, range) in Parser::new_ext(text, OPTIONS).into_offset_iter() {
        match event {
            Event::Text(_) if is_code || is_address => {}
            Event::Text(_) => {
                if let Some(paragraph) = paragraphs.last_mut() {
                    find_dollars(text, range, paragraph);
                }
            }
            Event::Start(Tag::Link { link_type, .. } | Tag::Image { link_type, .. }) => {
                // The text of these is also their address or label.
                is_address = !matches!(link_type, LinkType::Inline | LinkType::Reference);
            }
            Event::End(TagEnd::Link | TagEnd::Image) => is_address = false,
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough)
            | Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough) => {}
            Event::Start(tag) => {
                is_code = matches!(tag, Tag::CodeBlock(_) | Tag::HtmlBlock);
                paragraphs.push(Vec::new());
            }
            Event::End(_) => {
                is_code = false;
                paragraphs.push(Vec::new());
            }
            _ => {}
        }
    }
    paragraphs
}

fn find_dollars(text: &str, range: Range<usize>, found: &mut Vec<Dollars>) {
    for (offset, _) in text[range.clone()].match_indices('$') {
        let at = range.start + offset;
        let before = &text.as_bytes()[..at];
        let backslashes = before.iter().rev().take_while(|&&b| b == b'\\').count();
        if backslashes % 2 == 1 {
            continue;
        }
        match found.last_mut() {
            Some(last) if last.end == at => last.end += 1,
            _ => found.push(at..at + 1),
        }
    }
}

/// Pairs the dollar signs like the parser, but only where they can mark a formula.
fn plain_dollars(text: &str, paragraph: &[Dollars]) -> Vec<usize> {
    let mut plain = Vec::new();
    let mut index = 0;
    while let Some(open) = paragraph.get(index) {
        let close = paragraph.get(index + 1);
        if close.is_some_and(|close| is_formula(text, open, close)) {
            index += 2;
        } else {
            plain.extend(open.clone());
            index += 1;
        }
    }
    plain
}

fn is_formula(text: &str, open: &Dollars, close: &Dollars) -> bool {
    let content = &text[open.end..close.start];
    // Never valid in LaTeX, but common between two dollar signs in code.
    if !is_balanced(content, "{", "}") {
        return false;
    }
    if open.len() == 2 && close.len() == 2 {
        return !content.trim().is_empty();
    }
    let (before, after) = (&text[..open.start], &text[close.end..]);
    open.len() == 1
        && close.len() == 1
        && content.trim() == content
        // US$5, $5/$10 and $HOME:$PATH, but also the $n$th element.
        && !before.ends_with(|c: char| c.is_ascii_alphanumeric())
        && (!after.starts_with(|c: char| c.is_ascii_alphanumeric()) || after.starts_with("th"))
        && !is_price(content)
}

/// An amount and prose, as in "$5 now or 10$" and "$5 (or 6$)".
fn is_price(content: &str) -> bool {
    let after = content.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','));
    let word = after.trim_start();
    after.len() < content.len()
        && word.len() < after.len()
        && (word.chars().take_while(char::is_ascii_alphabetic).count() >= 2
            || !is_balanced(content, "([", ")]"))
}

/// Whether each bracket has its pair, whatever the kind: `(0, 1]` is a valid interval.
fn is_balanced(content: &str, open: &str, close: &str) -> bool {
    let mut depth = 0_usize;
    let mut is_escaped = false;
    for c in content.chars() {
        if is_escaped {
            is_escaped = false;
        } else if c == '\\' {
            is_escaped = true;
        } else if open.contains(c) {
            depth += 1;
        } else if close.contains(c) {
            let Some(left) = depth.checked_sub(1) else {
                return false;
            };
            depth = left;
        }
    }
    depth == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows the dollar signs that are only text as `S`.
    fn marked(text: &str) -> String {
        mark(text).map_or_else(
            || text.to_owned(),
            |marked| marked.text.replace(marked.stand_in, "S"),
        )
    }

    #[test]
    fn prices_and_names_are_text() {
        for text in [
            "It costs $5.",
            "$5 and $10",
            "$5/$10",
            "$5-$10, $5–$10",
            "**$5**/**$10**",
            "US$5 or EUR$6",
            "$5 now or 10$",
            "a $5 (or 10$) b",
            "{\"$\"} or {\"$\"}",
            "$1,000.50 each, 3$",
            "$HOME/bin:$PATH",
            "$ x$ $x $",
            "$$$x$$$ $$$$",
            "| $5 | 6$ |\n|---|---|\n| $5 | 6$ |",
            "$5\n\n6$",
            "- $5\n- 6$",
        ] {
            assert_eq!(marked(text), text.replace('$', "S"));
        }
    }

    #[test]
    fn formulas_code_and_addresses_are_left_alone() {
        for text in [
            "$x$ and $$y$$, ($z$) $n$th",
            "$5 \\times 3$ $2 x$ $3$ $2 (ab + c)$ $2 \\in (0, 3]$",
            "$\\{a\\}$ $\\frac{a}{b}$",
            "$a_1 b_1$ *a $x$ b*",
            "$$\na\n$$",
            "\\$5 or $x$ or \\$6",
            "`$5` `6$`",
            "```\n$5\n```",
            "    $5",
            "<https://a.b/$c>",
            "[$5]\n\n[$5]: https://a.b",
            "no dollars",
        ] {
            assert_eq!(marked(text), text);
        }
        assert_eq!(marked("$5 or $x$"), "S5 or $x$");
    }

    #[test]
    fn stand_ins_never_replace_a_character_of_the_text() {
        let marked = mark("\u{fe69} $5").expect("a stand-in is left");
        assert_eq!(marked.restore(&marked.text), "\u{fe69} $5");
        assert!(mark(&format!("$5{}", String::from_iter(STAND_INS))).is_none());
    }
}
