//! Converts Markdown to HTML. The result may contain raw HTML from the file and is not safe yet.

use std::borrow::Cow;

use pulldown_cmark::{BlockQuoteKind, Event, Options, Parser, Tag, html};

use super::figures::Figures;
use super::{dollars, footnotes, front_matter, headings, links, mdx, raw_tags};
use crate::drawing::IsWanted;

pub const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_FOOTNOTES)
    .union(Options::ENABLE_GFM);

/// The figures belong in the result, but only after it is sanitised.
pub fn to_html(text: &str, is_mdx: bool, is_wanted: IsWanted) -> (String, Figures) {
    let mut output = String::with_capacity(text.len() * 3 / 2);
    let (yaml, body) = front_matter::split(text);
    if let Some(yaml) = yaml {
        output.push_str(&front_matter::section(yaml));
    }
    let body = if is_mdx {
        Cow::Owned(mdx::fence_blocks(body))
    } else {
        Cow::Borrowed(body)
    };
    let Some(marked) = dollars::mark(&body) else {
        let figures = push_body(&mut output, &body, is_mdx, OPTIONS, is_wanted);
        return (output, figures);
    };
    let options = OPTIONS | Options::ENABLE_MATH;
    let mut html = String::with_capacity(body.len() * 3 / 2);
    let figures = push_body(&mut html, &marked.text, is_mdx, options, is_wanted);
    output.push_str(&marked.restore(&html));
    (output, figures)
}

fn push_body(
    output: &mut String,
    body: &str,
    is_mdx: bool,
    options: Options,
    is_wanted: IsWanted,
) -> Figures {
    if is_mdx {
        let events = Parser::new_ext(body, options).into_offset_iter();
        let body = mdx::wrap_inline(body, events);
        let events = Parser::new_ext(&body.text, options).into_offset_iter();
        push_events(output, mdx::show_tags(events, &body.spans), is_wanted)
    } else {
        push_events(
            output,
            raw_tags::show(Parser::new_ext(body, options)),
            is_wanted,
        )
    }
}

fn push_events(output: &mut String, events: Vec<Event>, is_wanted: IsWanted) -> Figures {
    let mut events = footnotes::move_to_end(events);
    headings::add_ids(&mut events);
    let (events, figures) = Figures::draw(events, is_wanted);
    let events = links::describe(events.into_iter());
    html::push_html(output, events.flat_map(with_alert_title));
    figures
}

/// The parser marks an alert only with a class, but its type must also be readable.
fn with_alert_title(event: Event) -> impl Iterator<Item = Event> {
    let title = match &event {
        Event::Start(Tag::BlockQuote(Some(kind))) => Some(match kind {
            BlockQuoteKind::Note => "Note",
            BlockQuoteKind::Tip => "Tip",
            BlockQuoteKind::Important => "Important",
            BlockQuoteKind::Warning => "Warning",
            BlockQuoteKind::Caution => "Caution",
        }),
        _ => None,
    };
    let title =
        title.map(|title| Event::Html(format!("<p class=\"alert-title\">{title}</p>\n").into()));
    std::iter::once(event).chain(title)
}
