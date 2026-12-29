//! Finds where `{expressions}` and JSX tags start and end inside a line or paragraph.

use std::collections::HashMap;
use std::ops::Range;

pub struct Jsx<'a> {
    bytes: &'a [u8],
    end: usize,
    /// Position of each unescaped `{` or `<`.
    starts: Vec<usize>,
    /// Position after the matching `}` of each `{` that has one.
    closings: HashMap<usize, usize>,
}

impl<'a> Jsx<'a> {
    /// `opaque` holds code spans and formulas in order; a bracket inside them is only text.
    pub fn scan(text: &'a str, range: Range<usize>, opaque: &[Range<usize>]) -> Self {
        let bytes = text.as_bytes();
        let mut opaque = opaque.iter().peekable();
        let mut starts = Vec::new();
        let mut closings = HashMap::new();
        let mut open = Vec::new();
        let mut at = range.start;
        while at < range.end {
            if let Some(span) = opaque.next_if(|span| span.start <= at) {
                at = at.max(span.end);
                continue;
            }
            match bytes[at] {
                b'\\' => at += 1,
                b'<' => starts.push(at),
                b'{' => {
                    starts.push(at);
                    open.push(at);
                }
                b'}' => {
                    if let Some(start) = open.pop() {
                        closings.insert(start, at + 1);
                    }
                }
                _ => {}
            }
            at += 1;
        }
        Self {
            bytes,
            end: range.end,
            starts,
            closings,
        }
    }

    pub fn starts(&self) -> &[usize] {
        &self.starts
    }

    /// `None` when the expression or tag that starts here never ends.
    pub fn end_of(&self, start: usize) -> Option<usize> {
        match self.bytes[start] {
            b'{' => self.closings.get(&start).copied(),
            _ => self.tag_end(start),
        }
    }

    fn tag_end(&self, start: usize) -> Option<usize> {
        let source = &self.bytes[..self.end];
        let name_start = start + 1 + usize::from(source.get(start + 1) == Some(&b'/'));
        let name = source[name_start.min(self.end)..]
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'$' | b'-'))
            .count();
        let mut at = name_start + name;
        let after_name = *source.get(at)?;
        let is_tag = match name {
            0 => after_name == b'>',
            _ => {
                (source[name_start].is_ascii_alphabetic()
                    || matches!(source[name_start], b'_' | b'$'))
                    && (after_name.is_ascii_whitespace() || matches!(after_name, b'/' | b'>'))
            }
        };
        if !is_tag {
            return None;
        }
        let mut quote = None;
        while let Some(&byte) = source.get(at) {
            match (quote, byte) {
                (Some(open), _) if open == byte => quote = None,
                (Some(_), _) => {}
                (None, b'"' | b'\'') => quote = Some(byte),
                (None, b'>') => return Some(at + 1),
                // Another tag; stopping here also keeps the total time linear.
                (None, b'<') => return None,
                (None, b'{') => {
                    at = *self.closings.get(&at)?;
                    continue;
                }
                (None, _) => {}
            }
            at += 1;
        }
        None
    }
}
