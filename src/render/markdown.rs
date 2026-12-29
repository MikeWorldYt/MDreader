//! Converts Markdown to HTML. The result may contain raw HTML from the file and is not safe yet.

use pulldown_cmark::{BlockQuoteKind, Event, Options, Parser, Tag, html};

use super::{footnotes, front_matter, headings, links, mdx, raw_tags};

const OPTIONS: Options = Options::ENABLE_TABLES
    .union(Options::ENABLE_TASKLISTS)
    .union(Options::ENABLE_STRIKETHROUGH)
    .union(Options::ENABLE_FOOTNOTES)
    .union(Options::ENABLE_GFM);

pub fn to_html(text: &str, is_mdx: bool) -> String {
    let mut output = String::with_capacity(text.len() * 3 / 2);
    let (yaml, body) = front_matter::split(text);
    if let Some(yaml) = yaml {
        output.push_str(&front_matter::section(yaml));
    }
    if is_mdx {
        let body = mdx::fence_blocks(body);
        let events = Parser::new_ext(&body, OPTIONS).into_offset_iter();
        let body = mdx::wrap_inline(&body, events);
        let events = Parser::new_ext(&body.text, OPTIONS).into_offset_iter();
        let events = mdx::show_tags(events, &body.spans);
        push_events(&mut output, events);
    } else {
        let events = raw_tags::show(Parser::new_ext(body, OPTIONS));
        push_events(&mut output, events);
    }
    output
}

fn push_events(output: &mut String, events: Vec<Event>) {
    let mut events = footnotes::move_to_end(events);
    headings::add_ids(&mut events);
    let events = links::describe(events.into_iter());
    html::push_html(output, events.flat_map(with_alert_title));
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
