//! Decides which attribute values MathML may keep. Sizes and colors come from the document, so
//! they could move or hide the text around a formula.

use std::borrow::Cow;

/// Wider spaces could push text out of the page.
const MAX_LENGTH: f32 = 20.0;

/// `None` removes the attribute.
pub fn attribute<'a>(name: &str, value: &'a str) -> Option<Cow<'a, str>> {
    let is_valid = match name {
        "depth" | "height" | "linethickness" | "maxsize" | "minsize" | "width" => {
            is_length(value, 0.0)
        }
        "displaystyle" | "largeop" | "movablelimits" | "stretchy" | "symmetric" => {
            matches!(value, "true" | "false")
        }
        "scriptlevel" => matches!(value, "0" | "1" | "2"),
        "style" => {
            let kept: Vec<_> = value.split("; ").filter(|part| is_style(part)).collect();
            return (!kept.is_empty()).then(|| kept.join("; ").into());
        }
        _ => true,
    };
    is_valid.then(|| value.into())
}

fn is_style(declaration: &str) -> bool {
    let Some((name, value)) = declaration.split_once(": ") else {
        return false;
    };
    match name {
        "background-color" | "color" => is_color(value),
        "border" => value.strip_prefix("0.06em solid ").is_some_and(is_color),
        "height" => is_length(value, 0.0),
        // Negative spaces, as in `\!`. A larger one could cover other text.
        "margin-left" => is_length(value, -1.0),
        _ => false,
    }
}

fn is_color(value: &str) -> bool {
    let numbers = value
        .strip_prefix("rgb(")
        .and_then(|rest| rest.strip_suffix(')'));
    numbers.is_some_and(|numbers| numbers.bytes().all(|b| b.is_ascii_digit() || b == b' '))
}

fn is_length(value: &str, minimum: f32) -> bool {
    let unit_start = value
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(unit_start);
    let ems = match unit {
        "em" => 1.0,
        "ex" => 0.5,
        "cm" => 2.4,
        "mm" => 0.24,
        "in" => 6.0,
        "pt" => 0.083,
        "pc" => 1.0,
        "px" => 0.0625,
        _ => return false,
    };
    number
        .parse::<f32>()
        .is_ok_and(|number| (minimum..=MAX_LENGTH).contains(&(number * ems)))
}
