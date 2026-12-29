//! Replaces formulas and diagrams with drawings, and the ones that cannot be drawn with their
//! source as code. The drawings are left out until the page is sanitised, because the tags of
//! MathML must stay forbidden in the document itself.

mod find;
mod mathml;
mod svg;
mod svg_values;
mod values;

use std::hash::{BuildHasher, RandomState};

use pulldown_cmark::Event;

use self::find::{Found, find};
use self::mathml::Cleaner;
use super::page::escape;
use super::tags::{Token, tokens};
use crate::drawing::{self, IsWanted, Kind, Order};
use crate::local_url;

const MAX_FORMULAS: usize = 5_000;
const MAX_DIAGRAMS: usize = 100;
const MAX_FORMULA_SOURCE: usize = 10_000;
const MAX_DIAGRAM_SOURCE: usize = 50_000;
/// The webview takes about two seconds to lay out this much MathML.
const MAX_MATHML: usize = 1024 * 1024;
/// A longer source is no use as the description of an image.
const MAX_DESCRIPTION: usize = 1_000;

pub struct Figures {
    /// Stands before the position of each figure in the page. It is random, because a document
    /// that could write it would move a figure into an attribute.
    marker: String,
    html: Vec<String>,
    diagrams: Vec<String>,
}

impl Figures {
    pub fn draw<'a>(events: Vec<Event<'a>>, is_wanted: IsWanted) -> (Vec<Event<'a>>, Self) {
        let mut figures = Self {
            marker: format!("mdreader-{:016x}-", RandomState::new().hash_one(0)),
            html: Vec::new(),
            diagrams: Vec::new(),
        };
        let found = find(&events);
        if found.is_empty() {
            return (events, figures);
        }
        let mut drawn = figures.draw_all(&found, is_wanted).into_iter();
        let mut found = found.into_iter().peekable();
        let mut output = Vec::with_capacity(events.len());
        let mut hidden_until = None;
        for (index, event) in events.into_iter().enumerate() {
            if let Some(figure) = found.next_if(|figure| *figure.events.start() == index)
                && let Some(html) = drawn.next().flatten()
            {
                hidden_until = Some(*figure.events.end());
                let is_block = matches!(event, Event::Start(_));
                output.push(figures.placeholder(html, is_block));
            }
            if hidden_until.is_some_and(|end| index <= end) {
                continue;
            }
            output.push(match event {
                Event::InlineMath(source) => Event::Code(format!("${source}$").into()),
                Event::DisplayMath(source) => Event::Code(format!("$${source}$$").into()),
                event => event,
            });
        }
        (output, figures)
    }

    /// Safe HTML for each figure, or `None` for the ones that stay code.
    fn draw_all(&mut self, found: &[Found], is_wanted: IsWanted) -> Vec<Option<String>> {
        // Formulas first, because they are quick and a diagram may use up the time.
        let mut order: Vec<usize> = (0..found.len()).collect();
        order.sort_by_key(|&index| found[index].kind == Kind::Diagram);
        let diagrams_start = order.partition_point(|&i| found[i].kind != Kind::Diagram);
        let mut wanted = order[..diagrams_start.min(MAX_FORMULAS)].to_vec();
        wanted.extend(order[diagrams_start..].iter().take(MAX_DIAGRAMS));
        wanted.retain(|&index| {
            let is_formula = found[index].kind != Kind::Diagram;
            let limit = if is_formula {
                MAX_FORMULA_SOURCE
            } else {
                MAX_DIAGRAM_SOURCE
            };
            found[index].source.len() <= limit
        });
        let orders: Vec<Order> = wanted
            .iter()
            .map(|&index| Order {
                kind: found[index].kind,
                source: &found[index].source,
            })
            .collect();
        let cleaner = Cleaner::new();
        let mut mathml_size = 0;
        let mut html = vec![None; found.len()];
        for (index, drawing) in wanted.into_iter().zip(drawing::draw(&orders, is_wanted)) {
            let Some(drawing) = drawing else { continue };
            html[index] = if found[index].kind == Kind::Diagram {
                self.add_diagram(drawing, &found[index].source)
            } else if mathml_size + drawing.len() <= MAX_MATHML {
                cleaner.clean(&drawing)
            } else {
                None
            };
            if found[index].kind != Kind::Diagram {
                mathml_size += html[index].as_ref().map_or(0, String::len);
            }
        }
        html
    }

    fn add_diagram(&mut self, svg: String, source: &str) -> Option<String> {
        let (width, height) = svg::check(&svg)?;
        let address = local_url::write_diagram(self.diagrams.len());
        self.diagrams.push(svg);
        let description = if source.len() > MAX_DESCRIPTION {
            "Diagram".to_owned()
        } else {
            escape(source.trim())
        };
        Some(format!(
            "<img class=\"diagram\" src=\"{address}\" width=\"{width:.0}\" height=\"{height:.0}\" \
             alt=\"{description}\">"
        ))
    }

    fn placeholder<'a>(&mut self, html: String, is_block: bool) -> Event<'a> {
        let placeholder = format!("{}{};", self.marker, self.html.len());
        self.html.push(html);
        if is_block {
            Event::Html(format!("<p>{placeholder}</p>\n").into())
        } else {
            Event::InlineHtml(placeholder.into())
        }
    }

    /// `html` must be sanitised already. Each figure appears once, and only as text: the HTML
    /// parser may have copied its placeholder with an element around it, or into an attribute.
    pub fn insert(&mut self, html: &str) -> String {
        let mut output = String::with_capacity(html.len());
        for token in tokens(html) {
            match token {
                Token::Text(text) => self.insert_in_text(text, &mut output),
                Token::Start { source, .. } | Token::End { source, .. } => output.push_str(source),
                Token::Dropped { .. } => {}
            }
        }
        output
    }

    fn insert_in_text(&mut self, text: &str, output: &mut String) {
        let mut parts = text.split(&self.marker);
        output.push_str(parts.next().unwrap_or_default());
        for part in parts {
            let (index, after) = part.split_once(';').unwrap_or_default();
            let figure = index
                .parse()
                .ok()
                .and_then(|index: usize| self.html.get_mut(index))
                .map(std::mem::take);
            output.push_str(&figure.unwrap_or_default());
            output.push_str(after);
        }
    }

    pub fn into_diagrams(self) -> Vec<String> {
        self.diagrams
    }
}
