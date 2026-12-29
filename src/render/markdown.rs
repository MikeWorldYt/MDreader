//! Converts Markdown to HTML. The result may contain raw HTML from the file and is not safe yet.

use pulldown_cmark::{Options, Parser, html};

pub fn to_html(text: &str) -> String {
    let mut output = String::with_capacity(text.len() * 3 / 2);
    html::push_html(&mut output, Parser::new_ext(text, Options::empty()));
    output
}
