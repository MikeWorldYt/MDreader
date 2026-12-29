//! Shows tags such as `<style>` and unclosed comments as text. HTML reads all that follows
//! them as their content, so removing them later would also remove the rest of the document.

use pulldown_cmark::{Event, Tag, TagEnd};

use super::tags::{RAW_TEXT, Token, tokens};

pub fn show<'a>(events: impl Iterator<Item = Event<'a>>) -> Vec<Event<'a>> {
    let mut output = Vec::new();
    let mut html_block: Option<String> = None;
    for event in events {
        match event {
            Event::Start(Tag::HtmlBlock) => html_block = Some(String::new()),
            Event::End(TagEnd::HtmlBlock) => {
                let html = html_block.take().unwrap_or_default();
                push_block(&mut output, &html);
            }
            Event::Html(text) | Event::Text(text) if html_block.is_some() => {
                html_block.get_or_insert_default().push_str(&text);
            }
            Event::InlineHtml(tag) if is_open(&tag) => output.push(Event::Text(tag)),
            event => output.push(event),
        }
    }
    output
}

/// Whether HTML reads more than `tag` as part of it. Markdown and HTML disagree on where some
/// tags end: `<? > <b title=" ?>` is one tag for Markdown, but leaves a value open in HTML.
fn is_open(tag: &str) -> bool {
    let mut tokens = tokens(tag);
    tokens.by_ref().any(|token| hides_what_follows(&token)) || !tokens.rest().is_empty()
}

fn hides_what_follows(token: &Token) -> bool {
    match token {
        Token::Start { name, .. } | Token::End { name, .. } => RAW_TEXT.contains(&name.as_str()),
        Token::Dropped { is_open } => *is_open,
        Token::Text(_) => false,
    }
}

fn push_block(output: &mut Vec<Event>, html: &str) {
    let mut tokens = tokens(html);
    let mut rest = html;
    let mut plain = String::with_capacity(html.len());
    while let Some(token) = tokens.next() {
        // Longer than the tag itself for raw text elements and comments, which bring their content.
        let source = &rest[..rest.len() - tokens.rest().len()];
        rest = tokens.rest();
        if !hides_what_follows(&token) {
            plain.push_str(source);
            continue;
        }
        let is_long = source.trim_end().contains('\n');
        if is_long {
            plain.push_str("<pre><code>");
        }
        output.push(Event::Html(std::mem::take(&mut plain).into()));
        output.push(Event::Text(source.to_owned().into()));
        if is_long {
            plain.push_str("</code></pre>");
        }
    }
    output.push(Event::Html(plain.into()));
    // A tag that never ends would take the following blocks with it.
    if !rest.is_empty() {
        output.push(Event::Text(rest.to_owned().into()));
    }
}
