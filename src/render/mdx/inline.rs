//! Turns inline JSX and `{expressions}` into code spans, because Markdown would take
//! characters such as `*` out of them. Works on the source, using a first parse to know
//! which parts of it are text.

use std::collections::HashSet;
use std::ops::Range;

use pulldown_cmark::{Event, LinkType, Tag, TagEnd};

use super::jsx::Jsx;

/// The new source, and the positions in it of the code spans added here.
pub struct Wrapped {
    pub text: String,
    pub spans: HashSet<usize>,
}

pub fn wrap<'a>(text: &str, events: impl Iterator<Item = (Event<'a>, Range<usize>)>) -> Wrapped {
    let mut output = Wrapped {
        text: String::with_capacity(text.len() * 9 / 8),
        spans: HashSet::new(),
    };
    let mut copied = 0;
    let mut run = Run::default();
    let mut in_code_block = false;
    let mut in_fixed_link = false;
    for (event, range) in events {
        match event {
            Event::Start(Tag::Link { link_type, .. } | Tag::Image { link_type, .. }) => {
                // The text of these is also their address or label.
                in_fixed_link |= !matches!(link_type, LinkType::Inline | LinkType::Reference);
                run.extend(&range);
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                in_fixed_link = false;
                run.extend(&range);
            }
            Event::Text(_) if !in_code_block => {
                run.extend(&range);
                if !in_fixed_link {
                    run.text.push(range);
                }
            }
            Event::InlineHtml(tag) => {
                run.extend(&range);
                if tag.contains('{') {
                    run.text.push(range.start..range.start + 1);
                }
            }
            Event::Code(_) => {
                run.extend(&range);
                run.opaque.push(range.clone());
                run.code.push(range);
            }
            Event::InlineMath(_) | Event::DisplayMath(_) => {
                run.extend(&range);
                run.opaque.push(range);
            }
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough)
            | Event::End(TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough)
            | Event::FootnoteReference(_)
            | Event::SoftBreak
            | Event::HardBreak => run.extend(&range),
            event => {
                std::mem::take(&mut run).wrap(text, &mut copied, &mut output);
                match event {
                    Event::Start(Tag::CodeBlock(_)) => in_code_block = true,
                    Event::End(TagEnd::CodeBlock) => in_code_block = false,
                    _ => {}
                }
            }
        }
    }
    run.wrap(text, &mut copied, &mut output);
    output.text.push_str(&text[copied..]);
    output
}

/// Consecutive inline content: a paragraph, heading, table cell or tight list item.
#[derive(Default)]
struct Run {
    range: Option<Range<usize>>,
    /// Where a tag or expression may start.
    text: Vec<Range<usize>>,
    code: Vec<Range<usize>>,
    /// Code spans and formulas, where a bracket is only text.
    opaque: Vec<Range<usize>>,
}

impl Run {
    fn extend(&mut self, range: &Range<usize>) {
        let whole = self.range.get_or_insert_with(|| range.clone());
        whole.start = whole.start.min(range.start);
        whole.end = whole.end.max(range.end);
    }

    fn wrap(self, source: &str, copied: &mut usize, output: &mut Wrapped) {
        let Some(range) = self.range.clone() else {
            return;
        };
        let found = self.find(source, range.clone());
        if found.is_empty() {
            return;
        }
        // A length found nowhere in the run cannot pair with the author's own backticks.
        let used: HashSet<usize> = source[range]
            .split(|c| c != '`')
            .map(str::len)
            .filter(|&length| length > 0)
            .collect();
        let length = (1..).find(|n| !used.contains(n)).unwrap_or(1);
        let ticks = "`".repeat(length);
        for span in found {
            let code = &source[span.clone()];
            let touches_backtick =
                source[..span.start].ends_with('`') || source[span.end..].starts_with('`');
            // Three backticks could open a fence, unless they also close on the same line.
            if touches_backtick || (length >= 3 && code.contains('\n')) {
                continue;
            }
            output.text.push_str(&source[*copied..span.start]);
            output.spans.insert(output.text.len());
            // The parser removes these spaces again.
            let is_bounded = code.starts_with('`') || code.ends_with('`');
            let space = if is_bounded { " " } else { "" };
            output
                .text
                .push_str(&format!("{ticks}{space}{code}{space}{ticks}"));
            *copied = span.end;
        }
    }

    /// Tags and expressions, each joined with the code spans that touch it, because two
    /// spans in a row would share their backticks.
    fn find(self, source: &str, range: Range<usize>) -> Vec<Range<usize>> {
        let jsx = Jsx::scan(source, range, &self.opaque);
        let mut text = self.text.into_iter().peekable();
        let mut code = self.code.into_iter().peekable();
        let mut found: Vec<Range<usize>> = Vec::new();
        for &start in jsx.starts() {
            if found.last().is_some_and(|last| start < last.end) {
                continue;
            }
            while text.next_if(|part| part.end <= start).is_some() {}
            if text.peek().is_none_or(|part| start < part.start) {
                continue;
            }
            let Some(mut end) = jsx.end_of(start) else {
                continue;
            };
            let mut start = start;
            while let Some(span) = code.next_if(|span| span.start <= end) {
                if span.end == start {
                    start = span.start;
                }
                if span.end > start {
                    end = end.max(span.end);
                }
            }
            match found.last_mut() {
                Some(last) if last.end >= start => last.end = end,
                _ => found.push(start..end),
            }
        }
        found
    }
}
