//! Shows the parts of MDX that are code as code, because MDreader never runs them.
//! A heuristic, not an MDX parser; its one hard rule is that no content may be lost.

mod blocks;
mod brackets;
mod container;
mod fence;
mod inline;
mod jsx;
mod raw_html;

use std::collections::HashSet;
use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Tag, TagEnd};

pub use blocks::fence_blocks;
pub use inline::wrap as wrap_inline;

use super::page::escape;
use super::sanitize;
use super::tags::{Token, tokens};

/// Info string of generated fences, which tells them from the author's own code blocks.
const MARKER: &str = "mdreader-mdx";

/// Catches what `fence_blocks` leaves: inline tags, and HTML blocks inside lists and quotes.
/// `spans` holds the positions of the code spans that `wrap_inline` added.
pub fn show_tags<'a>(
    events: impl Iterator<Item = (Event<'a>, Range<usize>)>,
    spans: &HashSet<usize>,
) -> Vec<Event<'a>> {
    let html_tags = sanitize::document_tags();
    let mut output = Vec::new();
    let mut html_block: Option<String> = None;
    let mut in_generated_fence = false;
    let mut image_depth = 0;
    for (event, range) in events {
        match event {
            Event::Start(Tag::HtmlBlock) => html_block = Some(String::new()),
            Event::End(TagEnd::HtmlBlock) => {
                let html = html_block.take().unwrap_or_default();
                output.push(Event::Html(if is_plain_html(&html, &html_tags) {
                    html.into()
                } else {
                    format!("{}{}{}", code_start(), escape(&html), code_end()).into()
                }));
            }
            Event::Html(text) | Event::Text(text) if html_block.is_some() => {
                html_block.get_or_insert_default().push_str(&text);
            }
            Event::InlineHtml(tag) if !is_plain_html(&tag, &html_tags) => {
                output.push(inline_code(tag, image_depth > 0));
            }
            Event::Code(code) if spans.contains(&range.start) => {
                output.push(inline_code(code, image_depth > 0));
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if &*info == MARKER => {
                in_generated_fence = true;
                output.push(Event::Html(code_start().into()));
            }
            Event::End(TagEnd::CodeBlock) if in_generated_fence => {
                in_generated_fence = false;
                output.push(Event::Html(CowStr::Borrowed(code_end())));
            }
            event => {
                match event {
                    Event::Start(Tag::Image { .. }) => image_depth += 1,
                    Event::End(TagEnd::Image) => image_depth -= 1,
                    _ => {}
                }
                output.push(event);
            }
        }
    }
    output
}

/// Written as HTML to tell it from the author's own code, which counts in heading ids.
fn inline_code(code: CowStr, in_image: bool) -> Event {
    if in_image {
        // The description of an image is plain text.
        return Event::Text(code);
    }
    Event::InlineHtml(format!("<code>{}</code>", escape(&code)).into())
}

fn code_start() -> &'static str {
    "<pre class=\"mdx\"><code>"
}

fn code_end() -> &'static str {
    "</code></pre>\n"
}

/// False when the HTML has a component, an expression, or anything the sanitiser would drop.
fn is_plain_html(html: &str, html_tags: &HashSet<&str>) -> bool {
    let mut tokens = tokens(html);
    let only_plain_tags = tokens.by_ref().all(|token| match token {
        Token::Text(_) => true,
        Token::Dropped { .. } => false,
        Token::Start { name, source } | Token::End { name, source } => {
            let written_name = source.trim_start_matches(['<', '/']);
            html_tags.contains(name.as_str())
                && !written_name.starts_with(|c: char| c.is_ascii_uppercase())
                && !source.contains('{')
                && !source.contains("className")
        }
    });
    only_plain_tags && tokens.rest().is_empty()
}
