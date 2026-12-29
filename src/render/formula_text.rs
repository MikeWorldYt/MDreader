//! Tells a formula from other text between two dollar signs: prices, shell variables and names.

use std::ops::Range;

/// One or two adjacent dollar signs, or a longer run, which never marks a formula.
pub type Dollars = Range<usize>;

/// Endings that may touch a formula, as in the $n$th element or all $x$s.
const ENDINGS: &[&str] = &["th", "st", "nd", "rd", "s"];

/// `inner` has the dollar signs between both. Only a formula with `$$` can have any.
pub fn is_formula(text: &str, open: &Dollars, inner: &[Dollars], close: &Dollars) -> bool {
    let content = &text[open.end..close.start];
    // Never valid in LaTeX, but common between two dollar signs in code.
    if !is_balanced(content, "{", "}") {
        return false;
    }
    if open.len() == 2 {
        return !content.trim().is_empty() && are_in_braces(text, open.end, inner);
    }
    open.len() == 1
        && close.len() == 1
        && content.trim() == content
        && !is_name(&text[..open.start], content, &text[close.end..])
        && !is_price(content)
}

/// As in `\text{ if $x$ }`. Elsewhere LaTeX does not allow a dollar sign.
fn are_in_braces(text: &str, start: usize, inner: &[Dollars]) -> bool {
    let mut depth = 0_usize;
    let mut from = start;
    inner.iter().all(|dollars| {
        for c in unescaped(&text[from..dollars.start]) {
            match c {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        from = dollars.end;
        depth > 0
    })
}

/// US$5, $5/$10, $HOME:$PATH, ${HOME}/${USER}, $(pwd)/$(id) and "cost ($) or price ($)".
fn is_name(before: &str, content: &str, after: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let has_ending = ENDINGS.iter().any(|ending| {
        let rest = after.strip_prefix(ending);
        rest.is_some_and(|rest| !rest.starts_with(is_word))
    });
    let is_enclosed = [('(', ')'), ('[', ']'), ('"', '"'), ('\'', '\'')]
        .iter()
        .any(|&(open, close)| before.ends_with(open) && content.starts_with(close));
    before.ends_with(|c: char| c.is_ascii_alphanumeric())
        || after.starts_with(is_word) && !has_ending
        || after.starts_with('{')
        || after.starts_with('(') && content.starts_with('(')
        || is_enclosed
}

/// An amount and prose, as in "$5 now or 10$", "$5 (or 6$)" and "$20/month or 200$".
fn is_price(content: &str) -> bool {
    let Some((has_unit, after)) = amount(content) else {
        return false;
    };
    let second = after.strip_prefix(['/', '-', '–']).and_then(amount);
    if has_unit && second.is_some_and(|(_, rest)| rest.is_empty()) {
        return true;
    }
    if !content.contains('\\') && !is_balanced(content, "([", ")]") {
        return true;
    }
    let word = after.trim_start();
    if word.len() < after.len() {
        return letters(word) >= 2;
    }
    let Some(period) = after.strip_prefix('/') else {
        return false;
    };
    let rest = &period[letters(period)..];
    letters(period) >= 3 && rest.starts_with(' ') && letters(rest.trim_start()) >= 2
}

/// Splits "5M/10M" after the first amount, and tells whether it has a unit.
fn amount(text: &str) -> Option<(bool, &str)> {
    let after = text.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ','));
    if after.len() == text.len() {
        return None;
    }
    let unit = after
        .strip_prefix(['K', 'M', 'B', 'k'])
        .filter(|rest| letters(rest) == 0);
    Some((unit.is_some(), unit.unwrap_or(after)))
}

fn letters(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_alphabetic).count()
}

/// Whether each bracket has its pair, whatever the kind: `(0, 1]` is a valid interval.
fn is_balanced(content: &str, open: &str, close: &str) -> bool {
    let mut depth = 0_usize;
    for c in unescaped(content) {
        if open.contains(c) {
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

/// The characters that are not part of an escape such as `\{`.
fn unescaped(text: &str) -> impl Iterator<Item = char> {
    let mut is_escaped = false;
    text.chars().filter(move |&c| {
        let is_plain = !is_escaped && c != '\\';
        is_escaped = !is_escaped && c == '\\';
        is_plain
    })
}
