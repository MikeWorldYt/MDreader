//! Removes everything from MathML that is not part of a formula. The LaTeX library copies some
//! commands without escaping, so a formula can bring any HTML with it.

use std::collections::{HashMap, HashSet};

use ammonia::Builder;

use super::values::{attribute, has_few_negative_spaces};
use crate::render::tags::{Token, tokens};

/// Far above real formulas. The HTML parser takes quadratic time on deep nesting.
const MAX_DEPTH: usize = 50;

const TAGS: &[&str] = &[
    "math",
    "mfrac",
    "mi",
    "mn",
    "mo",
    "mover",
    "mroot",
    "mrow",
    "mspace",
    "msqrt",
    "msub",
    "msubsup",
    "msup",
    "mtable",
    "mtd",
    "mtext",
    "mtr",
    "munder",
    "munderover",
];
const ATTRIBUTES: &[(&str, &[&str])] = &[
    ("math", &["display"]),
    ("mfrac", &["linethickness"]),
    ("mi", &["mathvariant"]),
    (
        "mo",
        &[
            "largeop",
            "maxsize",
            "minsize",
            "movablelimits",
            "stretchy",
            "symmetric",
        ],
    ),
    ("mspace", &["depth", "height", "width"]),
];
const CLASSES: &[(&str, &[&str])] = &[
    ("mi", &["small"]),
    ("mo", &["small"]),
    ("mrow", &["mop-negated"]),
    (
        "mtable",
        &[
            "menv-align",
            "menv-alignlike",
            "menv-arraylike",
            "menv-cases",
            "menv-cells-left",
            "menv-cells-right",
            "menv-multline",
        ],
    ),
    (
        "mtd",
        &[
            "cell-left",
            "cell-right",
            "menv-border-only",
            "menv-left-dashed",
            "menv-left-solid",
            "menv-right-dashed",
            "menv-right-solid",
        ],
    ),
    ("mtr", &["menv-hdashline", "menv-hline"]),
];

pub struct Cleaner(Builder<'static>);

impl Cleaner {
    pub fn new() -> Self {
        let mut builder = Builder::empty();
        let attributes = ATTRIBUTES
            .iter()
            .map(|(tag, names)| (*tag, names.iter().copied().collect()));
        builder
            .tags(TAGS.iter().copied().collect())
            .clean_content_tags(HashSet::from(["script", "style"]))
            .tag_attributes(HashMap::from_iter(attributes))
            .generic_attributes(HashSet::from(["displaystyle", "scriptlevel", "style"]))
            .link_rel(None)
            .attribute_filter(|_, name, value| attribute(name, value));
        for (tag, classes) in CLASSES {
            builder.add_allowed_classes(*tag, *classes);
        }
        Self(builder)
    }

    /// `None` when the formula is not well-formed, nested too deeply, or could cover other text.
    pub fn clean(&self, mathml: &str) -> Option<String> {
        if !has_valid_structure(mathml) {
            return None;
        }
        let html = self.0.clean(mathml).to_string();
        has_few_negative_spaces(&html).then_some(html)
    }
}

/// The webview shows an element with a wrong number of parts as a plain row, which reads as
/// another formula.
fn has_valid_structure(mathml: &str) -> bool {
    let mut open: Vec<(String, usize)> = Vec::new();
    for token in tokens(mathml) {
        match token {
            Token::Start { name, source } => {
                if let Some((_, parts)) = open.last_mut() {
                    *parts += 1;
                }
                if !source.ends_with("/>") {
                    open.push((name, 0));
                }
            }
            Token::End { name, .. } => {
                let is_valid = open.pop().is_some_and(|(opened, parts)| {
                    opened == name && expected_parts(&name).is_none_or(|count| count == parts)
                });
                if !is_valid {
                    return false;
                }
            }
            Token::Text(_) | Token::Dropped { .. } => {}
        }
        if open.len() > MAX_DEPTH {
            return false;
        }
    }
    open.is_empty()
}

fn expected_parts(tag: &str) -> Option<usize> {
    match tag {
        "mfrac" | "mover" | "mroot" | "msub" | "msup" | "munder" => Some(2),
        "msubsup" | "munderover" => Some(3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(mathml: &str) -> String {
        Cleaner::new().clean(mathml).unwrap_or_default()
    }

    #[test]
    fn formulas_are_kept_as_they_are() {
        for content in [
            "<mfrac linethickness=\"0em\"><mi>a</mi><mn>2</mn></mfrac>",
            "<mspace width=\"0.2em\"></mspace><mi mathvariant=\"normal\">x</mi>",
            "<mspace style=\"margin-left: -0.2em\"></mspace>",
            "<mrow style=\"color: rgb(255 0 0); background-color: rgb(0 0 1)\"></mrow>",
            "<mtable class=\"menv-arraylike\"><mtr class=\"menv-hline\"><mtd>a</mtd></mtr></mtable>",
            "<mo stretchy=\"true\">(</mo><mrow scriptlevel=\"1\">x</mrow>",
        ] {
            let mathml = format!("<math display=\"block\">{content}</math>");
            assert_eq!(clean(&mathml), mathml);
        }
    }

    #[test]
    fn everything_else_is_removed() {
        for (hostile, expected) in [
            ("<script>alert(1)</script>x", "x</math>"),
            ("<style>*{display:none}</style>x", "x</math>"),
            ("<a href=\"https://evil.example/\">x</a>", "</math>"),
            // The HTML parser ends the formula before this tag.
            ("<img src=x onerror=alert(1) />x", "</math>x"),
            (
                "<mtext><iframe src=\"//evil\"></iframe>x</mtext>",
                "<mtext>x</mtext></math>",
            ),
            (
                "<mi href=\"https://evil.example/\" onclick=\"a\" id=\"a\">x</mi>",
                "<mi>x</mi></math>",
            ),
            (
                "<mi class=\"notice\">x</mi>",
                "<mi class=\"\">x</mi></math>",
            ),
            (
                "<mi style=\"position: fixed; color: url(//evil)\">x</mi>",
                "<mi>x</mi></math>",
            ),
            (
                "<mrow scriptlevel=\"-99\">x</mrow>",
                "<mrow>x</mrow></math>",
            ),
            ("<mspace width=\"9999em\"/>", "<mspace></mspace></math>"),
            (
                "<mspace style=\"margin-left: -500em\"/>",
                "<mspace></mspace></math>",
            ),
            (
                "<mspace width=\"nanem\" height=\"infem\"/>",
                "<mspace></mspace></math>",
            ),
        ] {
            let html = clean(&format!("<math><mi>a</mi>{hostile}</math>"));
            assert_eq!(html, format!("<math><mi>a</mi>{expected}"), "{hostile}");
        }
    }

    #[test]
    fn broken_formulas_are_refused() {
        for content in [
            "<img src=x onerror=alert(1)>",
            "</math><p>x</p>",
            "<mi>x",
            "<mrow><mi></mrow></mi>",
            "<msup><mspace/><mi>x</mi><mn>2</mn></msup>",
            "<munderover><mi>x</mi></munderover>",
            "<mfrac></mfrac>",
        ] {
            let html = Cleaner::new().clean(&format!("<math>{content}</math>"));
            assert_eq!(html, None, "{content}");
        }
    }

    #[test]
    fn negative_spaces_are_limited_in_total() {
        let repeated = |count: usize| {
            let space = "<mspace style=\"margin-left: -0.5em\"/>".repeat(count);
            Cleaner::new().clean(&format!("<math>{space}</math>"))
        };
        assert!(repeated(6).is_some());
        assert!(repeated(7).is_none());
    }

    #[test]
    fn deep_formulas_are_refused() {
        let nested = |depth: usize| {
            let (open, close) = ("<mrow>".repeat(depth), "</mrow>".repeat(depth));
            Cleaner::new().clean(&format!("<math>{open}{close}</math>"))
        };
        assert!(nested(MAX_DEPTH - 1).is_some());
        assert!(nested(MAX_DEPTH).is_none());
    }
}
