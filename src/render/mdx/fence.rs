//! Tracks the author's code fences line by line, so that code inside them is left alone.

pub struct Fence {
    pub marker: char,
    pub length: usize,
    /// Column where the content of the enclosing list item starts; 0 outside lists.
    indent: usize,
    quoted: bool,
}

impl Fence {
    pub fn opened_by(line: &str) -> Option<Self> {
        let mut rest = line;
        let mut indent = 0;
        let mut quoted = false;
        loop {
            let spaces = rest.len() - rest.trim_start_matches(' ').len();
            if spaces > 3 {
                return None;
            }
            rest = &rest[spaces..];
            if let Some(quote) = rest.strip_prefix('>') {
                quoted = true;
                rest = quote.strip_prefix(' ').unwrap_or(quote);
            } else if let Some(width) = list_marker_width(rest) {
                indent += spaces + width;
                rest = &rest[width..];
            } else {
                break;
            }
        }
        let marker = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let info = rest.trim_start_matches(marker);
        let length = rest.len() - info.len();
        let is_fence = length >= 3 && !(marker == '`' && info.contains('`'));
        is_fence.then_some(Self {
            marker,
            length,
            indent,
            quoted,
        })
    }

    pub fn closed_by(&self, line: &str) -> bool {
        let content = if self.quoted {
            line.trim_start_matches(['>', ' '])
        } else if indent_of(line) > self.indent + 3 {
            return false;
        } else {
            line.trim_start()
        };
        let content = content.trim_end();
        content.len() >= self.length && content.chars().all(|c| c == self.marker)
    }

    /// A fence also ends, without a closing line, where its quote or list item ends.
    pub fn ended_before(&self, line: &str) -> bool {
        if self.quoted {
            !line.trim_start().starts_with('>')
        } else {
            !line.trim().is_empty() && indent_of(line) < self.indent
        }
    }
}

pub fn indent_of(line: &str) -> usize {
    line.chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .fold(0, |column, c| match c {
            '\t' => column + 4 - column % 4,
            _ => column + 1,
        })
}

/// Width of `- ` or `1. ` at the start of the text, including one space.
fn list_marker_width(text: &str) -> Option<usize> {
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let mut after = text[digits..].chars();
    let marker = after.next()?;
    let is_marker = match digits {
        0 => matches!(marker, '-' | '+' | '*'),
        _ => digits <= 9 && matches!(marker, '.' | ')'),
    };
    (is_marker && after.next() == Some(' ')).then_some(digits + 2)
}
