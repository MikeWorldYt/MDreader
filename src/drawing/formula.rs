//! Turns LaTeX into MathML. Runs only in a drawing process.

use pulldown_latex::config::DisplayMode;
use pulldown_latex::{Parser, ParserError, RenderConfig, Storage, push_mathml};

/// The library puts this before a function such as `\sin`.
const SPACE: &str = "<mspace width=\"0.1667em\" />";
const TEXT: &str = "\\text{";
const SCRIPTS: [&str; 6] = [
    "<mover>",
    "<msub>",
    "<msubsup>",
    "<msup>",
    "<munder>",
    "<munderover>",
];

/// `None` when any part of the formula is invalid or not supported.
pub fn mathml(source: &str, is_block: bool) -> Option<String> {
    let source = split_text(source)?;
    let storage = Storage::new();
    // Collected first, because the writer would show an error in the middle of the formula.
    let events: Vec<_> = Parser::new(&source, &storage)
        .collect::<Result<_, _>>()
        .ok()?;
    let config = RenderConfig {
        display_mode: if is_block {
            DisplayMode::Block
        } else {
            DisplayMode::Inline
        },
        ..RenderConfig::default()
    };
    let mut output = String::new();
    let events = events.into_iter().map(Ok::<_, ParserError>);
    push_mathml(&mut output, events, config).ok()?;
    Some(move_spaces(&output))
}

/// Turns `\text{if $x$ is}` into `\text{if }x\text{ is}`, because the library shows the dollar
/// signs of a text as they are. `None` when one has no pair.
fn split_text(source: &str) -> Option<String> {
    let mut output = String::with_capacity(source.len());
    let mut parts = source.split(TEXT);
    output.push_str(parts.next()?);
    for part in parts {
        output.push_str(TEXT);
        let mut depth = 0_i32;
        let mut is_escaped = false;
        let mut is_formula = false;
        for c in part.chars() {
            if depth < 0 || is_escaped {
                is_escaped = false;
                output.push(c);
                continue;
            }
            match c {
                '\\' => is_escaped = true,
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            // Only where the braces around it belong to the text itself.
            if c != '$' {
                output.push(c);
            } else if depth != 0 {
                return None;
            } else {
                output.push_str(if is_formula { TEXT } else { "}" });
                is_formula = !is_formula;
            }
            if depth < 0 && is_formula {
                return None;
            }
        }
    }
    Some(output)
}

/// Takes the space out of an element with a function and its index, as in `2\log_2 x`, where
/// it would count as the first of the two parts.
fn move_spaces(mathml: &str) -> String {
    let mut output = String::with_capacity(mathml.len());
    for (index, part) in mathml.split(SPACE).enumerate() {
        if index > 0 {
            let mut at = output.len();
            while let Some(tag) = SCRIPTS.iter().find(|tag| output[..at].ends_with(**tag)) {
                at -= tag.len();
            }
            output.insert_str(at, SPACE);
        }
        output.push_str(part);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_inside_a_text_are_split_from_it() {
        for (source, expected) in [
            ("x", Some("x")),
            ("\\text{a b} \\frac{1}{2}", Some("\\text{a b} \\frac{1}{2}")),
            (
                "x\\text{ if $a_{1}$ or $b$}^2 \\text{c}",
                Some("x\\text{ if }a_{1}\\text{ or }b\\text{}^2 \\text{c}"),
            ),
            ("\\text{5\\$}", Some("\\text{5\\$}")),
            ("\\text{a $b}", None),
            ("\\text{a {$b$}}", None),
        ] {
            assert_eq!(split_text(source).as_deref(), expected, "{source}");
        }
    }
}
