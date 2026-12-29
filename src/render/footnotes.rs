//! Moves footnotes to the end of the document, numbered in the order they are referenced,
//! with links in both directions. The parser's own output leaves them where they were written.

use std::collections::HashMap;

use pulldown_cmark::{CowStr, Event, Tag, TagEnd};

struct Definition<'a> {
    label: CowStr<'a>,
    events: Vec<Event<'a>>,
}

pub fn move_to_end(events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let (body, mut definitions) = separate(events);
    if definitions.is_empty() {
        return body;
    }
    let mut numbering = Numbering::new(&definitions);
    let mut output = numbering.link(body);
    output.push(Event::Html("<div class=\"footnotes\">\n<ol>\n".into()));
    let mut unreferenced = 0..definitions.len();
    let mut position = 0;
    loop {
        if position == numbering.order.len() {
            // Shown after the others, because dropping them would hide part of the file.
            match unreferenced.find(|&index| numbering.references[index] == 0) {
                Some(index) => {
                    numbering.number(index);
                }
                None => break,
            }
        }
        let index = numbering.order[position];
        position += 1;
        output.push(Event::Html(format!("<li id=\"fn:{position}\">\n").into()));
        let referenced = numbering.references[index] > 0;
        let events = std::mem::take(&mut definitions[index].events);
        output.extend(numbering.link(events));
        if referenced {
            push_back_link(&mut output, position);
        }
        output.push(Event::Html("</li>\n".into()));
    }
    output.push(Event::Html("</ol>\n</div>\n".into()));
    output
}

fn separate(events: Vec<Event<'_>>) -> (Vec<Event<'_>>, Vec<Definition<'_>>) {
    let mut body = Vec::with_capacity(events.len());
    let mut definitions = Vec::new();
    let mut open: Vec<Definition> = Vec::new();
    for event in events {
        match event {
            Event::Start(Tag::FootnoteDefinition(label)) => open.push(Definition {
                label,
                events: Vec::new(),
            }),
            Event::End(TagEnd::FootnoteDefinition) => definitions.extend(open.pop()),
            event => match open.last_mut() {
                Some(definition) => definition.events.push(event),
                None => body.push(event),
            },
        }
    }
    (body, definitions)
}

fn push_back_link(output: &mut Vec<Event>, number: usize) {
    let link = format!(
        " <a class=\"footnote-back\" href=\"#fnref:{number}\" title=\"Back to the text\">\u{21a9}\u{fe0e}</a>"
    );
    let ends_with_paragraph = matches!(output.last(), Some(Event::End(TagEnd::Paragraph)));
    let position = output.len() - usize::from(ends_with_paragraph);
    output.insert(position, Event::InlineHtml(link.into()));
}

struct Numbering {
    /// Lowercase label to definition; the first one wins, as in GitHub.
    by_label: HashMap<String, usize>,
    /// Definitions in the order they are shown.
    order: Vec<usize>,
    /// Number shown for each definition.
    numbers: HashMap<usize, usize>,
    /// How many references each definition has so far.
    references: Vec<usize>,
}

impl Numbering {
    fn new(definitions: &[Definition]) -> Self {
        let mut by_label = HashMap::new();
        for (index, definition) in definitions.iter().enumerate() {
            by_label
                .entry(definition.label.to_lowercase())
                .or_insert(index);
        }
        Self {
            by_label,
            order: Vec::new(),
            numbers: HashMap::new(),
            references: vec![0; definitions.len()],
        }
    }

    fn link<'a>(&mut self, events: Vec<Event<'a>>) -> Vec<Event<'a>> {
        events
            .into_iter()
            .map(|event| match event {
                Event::FootnoteReference(label) => self.reference(&label),
                event => event,
            })
            .collect()
    }

    /// Queues the definition the first time, so that it is shown only once.
    fn number(&mut self, index: usize) -> usize {
        *self.numbers.entry(index).or_insert_with(|| {
            self.order.push(index);
            self.order.len()
        })
    }

    fn reference<'a>(&mut self, label: &str) -> Event<'a> {
        let Some(&index) = self.by_label.get(&label.to_lowercase()) else {
            return Event::Text(format!("[^{label}]").into());
        };
        let number = self.number(index);
        self.references[index] += 1;
        let id = match self.references[index] {
            1 => format!("fnref:{number}"),
            count => format!("fnref:{number}-{count}"),
        };
        Event::InlineHtml(
            format!(
                "<sup class=\"footnote-reference\"><a id=\"{id}\" href=\"#fn:{number}\">{number}</a></sup>"
            )
            .into(),
        )
    }
}
