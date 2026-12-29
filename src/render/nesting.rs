//! Limits how deeply HTML elements may nest. The HTML parser takes quadratic time on deep
//! nesting, so a tiny hostile file could freeze the window. Every element is closed
//! explicitly here, which keeps the depth the parser sees equal to the depth counted.

use super::tags::{Token, tokens};

/// Far above real documents, where even ten levels are rare.
pub const MAX_DEPTH: usize = 100;

const VOID: &[&str] = &["area", "br", "col", "hr", "img", "input", "wbr"];
const CELLS: &[&str] = &["table", "caption", "td", "th"];
const TABLE_PARTS: &[&str] = &[
    "table", "caption", "colgroup", "thead", "tbody", "tfoot", "tr", "td", "th",
];
const TABLE_SECTIONS: &[&str] = &["caption", "colgroup", "thead", "tbody", "tfoot"];
const BLOCKS: &[&str] = &[
    "article",
    "aside",
    "blockquote",
    "center",
    "dd",
    "details",
    "dl",
    "dt",
    "figcaption",
    "figure",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "li",
    "nav",
    "ol",
    "pre",
    "summary",
    "table",
    "ul",
];

/// Returns `None` above `MAX_DEPTH`. `allowed` gets the name and source of each tag. Tags it
/// refuses are dropped, their content is not; this also removes every tag that would switch
/// the HTML parser to other rules.
pub fn balance(html: &str, allowed: impl Fn(&str, &str) -> bool) -> Option<String> {
    let mut output = Balanced {
        html: String::with_capacity(html.len()),
        open: Vec::new(),
    };
    for token in tokens(html) {
        match token {
            Token::Text(text) => output.html.push_str(text),
            Token::Start { name, source } if allowed(&name, source) => {
                output.start(name, source)?;
            }
            Token::End { name, source } if allowed(&name, source) => output.end(&name),
            Token::Start { .. } | Token::End { .. } | Token::Dropped { .. } => {}
        }
    }
    Some(output.html)
}

struct Balanced {
    html: String,
    open: Vec<String>,
}

impl Balanced {
    fn start(&mut self, name: String, source: &str) -> Option<()> {
        self.close_implied(&name);
        self.html.push_str(source);
        if !VOID.contains(&name.as_str()) {
            if self.open.len() == MAX_DEPTH {
                return None;
            }
            self.open.push(name);
        }
        Some(())
    }

    fn end(&mut self, name: &str) {
        if TABLE_PARTS.contains(&name) {
            self.close(&[name], |open| open == "table");
        } else {
            self.close(&[name], |open| CELLS.contains(&open));
        }
    }

    /// HTML allows leaving out some end tags, so siblings must not count as nesting.
    fn close_implied(&mut self, name: &str) {
        if BLOCKS.contains(&name) || matches!(name, "p" | "div" | "hr") {
            self.close(&["p"], |open| CELLS.contains(&open));
        }
        let ends_item = |open: &str| BLOCKS.contains(&open) || CELLS.contains(&open);
        let ends_table = |open: &str| open == "table";
        match name {
            "li" => self.close(&["li"], ends_item),
            "dd" | "dt" => self.close(&["dd", "dt"], ends_item),
            "td" | "th" => self.close(&["td", "th"], ends_table),
            "tr" => self.close(&["tr"], ends_table),
            _ if TABLE_SECTIONS.contains(&name) => self.close(TABLE_SECTIONS, ends_table),
            _ => {}
        }
        if TABLE_PARTS.contains(&name) || name == "col" {
            self.leave_misplaced(name);
        }
    }

    /// Closes what is open between the parts of a table, where nothing else belongs. The HTML
    /// parser would copy it, with all its attributes, before the text of each following row.
    fn leave_misplaced(&mut self, name: &str) {
        let is_part = |open: &String| TABLE_PARTS.contains(&open.as_str());
        let Some(part) = self.open.iter().rposition(is_part) else {
            return;
        };
        let is_cell = matches!(self.open[part].as_str(), "caption" | "td" | "th");
        if name != "table" || !is_cell {
            self.close_from(part + 1);
        }
    }

    /// Closes the innermost of `names` and all inside it, unless a barrier is met first.
    fn close(&mut self, names: &[&str], is_barrier: impl Fn(&str) -> bool) {
        for (index, open) in self.open.iter().enumerate().rev() {
            if names.contains(&open.as_str()) {
                self.close_from(index);
                return;
            }
            if is_barrier(open) {
                return;
            }
        }
    }

    fn close_from(&mut self, index: usize) {
        for name in self.open.drain(index..).rev() {
            self.html.push_str("</");
            self.html.push_str(&name);
            self.html.push('>');
        }
    }
}
