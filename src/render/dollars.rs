//! Decides which dollar signs mark a formula. The parser accepts nearly any two of them, so
//! prices such as $5/$10 would become formulas and lose their formatting.

use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Parser, Tag, TagEnd};

use super::formula_text::{Dollars, is_formula};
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
    // Found once for all, so that many unpaired signs do not take quadratic time.
    let mut next_double = vec![None; paragraph.len()];
    for index in (1..paragraph.len()).rev() {
        next_double[index - 1] = if paragraph[index].len() == 2 {
            Some(index)
        } else {
            next_double[index]
        };
    }
    let mut plain = Vec::new();
    let mut index = 0;
    while let Some(open) = paragraph.get(index) {
        let close = if open.len() == 2 {
            next_double[index]
        } else {
            Some(index + 1).filter(|&next| next < paragraph.len())
        };
        let formula_end = close.filter(|&close| {
            is_formula(text, open, &paragraph[index + 1..close], &paragraph[close])
        });
        if let Some(end) = formula_end {
            index = end + 1;
        } else {
            plain.extend(open.clone());
            index += 1;
        }
    }
    plain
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
            "Revenue ($) and cost ($)",
            "[$] or [$], \"$\" or \"$\"",
            "${HOME}/${USER}",
            "$(pwd)/$(id)",
            "$_GET/$_POST",
            "$20/month (or 200$/year)",
            "$20/month or 200$",
            "$5M/10M$ $5k-10k$",
            "$5M now or 10M$",
            "$$ or $5, not $$",
            "$n$ths",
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
            "$x$s $1$st $2$nd $3$rd, $f$(x)",
            "$1/2$ $5/10$ $M/N$ $a/b (c + d)$",
            "$$x \\text{ if $a$ or $b$}$$ $$y$$",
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
