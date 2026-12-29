//! Finds the quotes and list items a line is in, because fences and HTML blocks end with them.

pub struct Container {
    /// Column where the content of the enclosing list item starts; 0 outside lists.
    pub indent: usize,
    pub quoted: bool,
}

impl Container {
    /// Also returns the line without its markers. `None` when it is too deep to start a block.
    pub fn of(line: &str) -> Option<(Self, &str)> {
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
                return Some((Self { indent, quoted }, rest));
            }
        }
    }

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
