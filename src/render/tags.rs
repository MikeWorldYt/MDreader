//! Splits HTML into text and tags in one linear pass, following the HTML tokenizer rules.
//! Comments and the content of raw text elements are only reported, because they never
//! reach the page.

/// Elements whose content HTML reads as text up to their end tag, or up to the end.
pub const RAW_TEXT: &[&str] = &["script", "style", "textarea", "title"];

pub enum Token<'a> {
    Text(&'a str),
    Start {
        name: String,
        source: &'a str,
    },
    End {
        name: String,
        source: &'a str,
    },
    /// A comment, or something HTML treats as one. Open when its end is missing; HTML then
    /// reads all that follows as part of it.
    Dropped {
        is_open: bool,
    },
}

pub struct Tokens<'a> {
    rest: &'a str,
}

pub fn tokens(html: &str) -> Tokens<'_> {
    Tokens { rest: html }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        let text_end = self.rest.find('<').unwrap_or(self.rest.len());
        if text_end > 0 {
            return Some(Token::Text(self.take(text_end)));
        }
        let after = self.rest.strip_prefix('<')?;
        if let Some(comment) = after.strip_prefix("!--") {
            let end = comment_end(comment);
            self.rest = &comment[end.unwrap_or(comment.len())..];
            Some(Token::Dropped {
                is_open: end.is_none(),
            })
        } else if after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let (name, source) = self.tag(1)?;
            if RAW_TEXT.contains(&name.as_str()) {
                self.rest = &self.rest[raw_text_end(self.rest, &name)..];
            }
            Some(Token::Start { name, source })
        } else if after.starts_with(['!', '?']) {
            Some(self.bogus_comment())
        } else if let Some(closing) = after.strip_prefix('/') {
            if closing.starts_with(|c: char| c.is_ascii_alphabetic()) {
                let (name, source) = self.tag(2)?;
                return Some(Token::End { name, source });
            }
            Some(self.bogus_comment())
        } else {
            self.take(1);
            // Left as it is, it could form a new tag once its neighbours are removed.
            Some(Token::Text("&lt;"))
        }
    }
}

impl<'a> Tokens<'a> {
    /// What is not read yet. At the end, a tag that never ends, which HTML drops.
    pub fn rest(&self) -> &'a str {
        self.rest
    }

    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        taken
    }

    /// `None` when the tag never ends; HTML drops such a tag and everything after it.
    fn tag(&mut self, name_start: usize) -> Option<(String, &'a str)> {
        let after = &self.rest[name_start..];
        let name_length = after
            .find(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
            .unwrap_or(after.len());
        let (name, attributes) = after.split_at(name_length);
        let length = name_start + name_length + attributes_end(attributes)?;
        Some((name.to_ascii_lowercase(), self.take(length)))
    }

    fn bogus_comment(&mut self) -> Token<'a> {
        let end = self.rest.find('>').map(|at| at + 1);
        self.take(end.unwrap_or(self.rest.len()));
        Token::Dropped {
            is_open: end.is_none(),
        }
    }
}

fn comment_end(comment: &str) -> Option<usize> {
    comment
        .match_indices('>')
        .find(|&(at, _)| {
            let text = &comment[..at];
            matches!(text, "" | "-") || text.ends_with("--") || text.ends_with("--!")
        })
        .map(|(at, _)| at + 1)
}

fn raw_text_end(text: &str, name: &str) -> usize {
    text.match_indices("</")
        .map(|(at, _)| at)
        .find(|at| {
            let candidate = &text.as_bytes()[at + 2..];
            candidate
                .get(..name.len())
                .is_some_and(|found| found.eq_ignore_ascii_case(name.as_bytes()))
                && candidate
                    .get(name.len())
                    .is_some_and(|next| next.is_ascii_whitespace() || matches!(next, b'/' | b'>'))
        })
        .unwrap_or(text.len())
}

/// A `>` ends the tag unless it is inside a quoted value, and quotes only count after `=`.
fn attributes_end(attributes: &str) -> Option<usize> {
    enum State {
        Gap,
        Name,
        AfterName,
        BeforeValue,
        Quoted(u8),
        Unquoted,
    }
    let mut state = State::Gap;
    for (at, byte) in attributes.bytes().enumerate() {
        state = match (state, byte) {
            (State::Quoted(quote), _) if byte == quote => State::Gap,
            (State::Quoted(quote), _) => State::Quoted(quote),
            (_, b'>') => return Some(at + 1),
            (State::BeforeValue, b'"' | b'\'') => State::Quoted(byte),
            (State::BeforeValue, _) if byte.is_ascii_whitespace() => State::BeforeValue,
            (State::Unquoted, _) if byte.is_ascii_whitespace() => State::Gap,
            (State::BeforeValue | State::Unquoted, _) => State::Unquoted,
            (State::Name | State::AfterName, b'=') => State::BeforeValue,
            (_, b'/') => State::Gap,
            (State::Name | State::AfterName, _) if byte.is_ascii_whitespace() => State::AfterName,
            (State::Gap, _) if byte.is_ascii_whitespace() => State::Gap,
            _ => State::Name,
        };
    }
    None
}
