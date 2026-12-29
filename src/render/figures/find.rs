//! Finds the formulas and diagrams among the events of a document.

use std::ops::RangeInclusive;

use pulldown_cmark::{CodeBlockKind, Event, Tag, TagEnd};

use crate::drawing::Kind;

/// A formula or diagram, and the events it takes up.
pub struct Found {
    pub events: RangeInclusive<usize>,
    pub kind: Kind,
    pub source: String,
}

pub fn find(events: &[Event]) -> Vec<Found> {
    let mut found = Vec::new();
    let mut image_depth = 0;
    let mut block: Option<Found> = None;
    for (index, event) in events.iter().enumerate() {
        let formula = |kind, source: &str| Found {
            events: index..=index,
            kind,
            source: source.to_owned(),
        };
        match event {
            Event::Start(Tag::Image { .. }) => image_depth += 1,
            Event::End(TagEnd::Image) => image_depth -= 1,
            // The description of an image is plain text.
            Event::InlineMath(source) if image_depth == 0 => {
                found.push(formula(Kind::InlineFormula, source));
            }
            Event::DisplayMath(source) if image_depth == 0 => {
                found.push(formula(Kind::BlockFormula, source));
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                block = block_kind(info).map(|kind| formula(kind, ""));
            }
            Event::Text(text) => {
                if let Some(block) = &mut block {
                    block.source.push_str(text);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(mut block) = block.take()
                    && !block.source.trim().is_empty()
                {
                    block.events = *block.events.start()..=index;
                    found.push(block);
                }
            }
            _ => {}
        }
    }
    found
}

fn block_kind(info: &str) -> Option<Kind> {
    match info.split_ascii_whitespace().next()? {
        "math" => Some(Kind::BlockFormula),
        "mermaid" => Some(Kind::Diagram),
        _ => None,
    }
}
