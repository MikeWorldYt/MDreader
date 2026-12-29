//! Turns LaTeX into MathML. Runs only in a drawing process.

use pulldown_latex::config::DisplayMode;
use pulldown_latex::{Parser, ParserError, RenderConfig, Storage, push_mathml};

/// The library puts this before a function such as `\sin`.
const SPACE: &str = "<mspace width=\"0.1667em\" />";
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
    let storage = Storage::new();
    // Collected first, because the writer would show an error in the middle of the formula.
    let events: Vec<_> = Parser::new(source, &storage)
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
