//! Tracks the author's code fences line by line, so that code inside them is left alone.

use super::container::{Container, indent_of};

pub struct Fence {
    pub marker: char,
    pub length: usize,
    container: Container,
}

impl Fence {
    pub fn opened_by(line: &str) -> Option<Self> {
        let (container, rest) = Container::of(line)?;
        let marker = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
        let info = rest.trim_start_matches(marker);
        let length = rest.len() - info.len();
        let is_fence = length >= 3 && !(marker == '`' && info.contains('`'));
        is_fence.then_some(Self {
            marker,
            length,
            container,
        })
    }

    pub fn closed_by(&self, line: &str) -> bool {
        let content = if self.container.quoted {
            line.trim_start_matches(['>', ' '])
        } else if indent_of(line) > self.container.indent + 3 {
            return false;
        } else {
            line.trim_start()
        };
        let content = content.trim_end();
        content.len() >= self.length && content.chars().all(|c| c == self.marker)
    }

    /// A fence also ends, without a closing line, where its quote or list item ends.
    pub fn ended_before(&self, line: &str) -> bool {
        self.container.ended_before(line)
    }
}
