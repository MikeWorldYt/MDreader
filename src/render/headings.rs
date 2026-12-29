//! Gives every heading a unique id, written as on GitHub, so that `#anchor` links work.

use std::collections::{HashMap, HashSet};

use pulldown_cmark::{Event, Tag, TagEnd};

pub fn add_ids(events: &mut [Event]) {
    let mut ids = Ids::default();
    let mut current: Option<(usize, String)> = None;
    for index in 0..events.len() {
        match &events[index] {
            Event::Start(Tag::Heading { .. }) => current = Some((index, String::new())),
            Event::Text(text) | Event::Code(text) | Event::InlineMath(text) => {
                if let Some((_, title)) = &mut current {
                    title.push_str(text);
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if let Some((_, title)) = &mut current {
                    title.push(' ');
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((start, title)) = current.take()
                    && let Event::Start(Tag::Heading { id, .. }) = &mut events[start]
                {
                    *id = ids.unique(&slug(&title)).map(Into::into);
                }
            }
            _ => {}
        }
    }
}

fn slug(title: &str) -> String {
    title
        .trim()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') || is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// The standard library has no direct test for marks, but it escapes them only at the start
/// of a string, where there is no letter to combine with.
fn is_combining_mark(c: char) -> bool {
    !c.is_ascii() && c.escape_debug().len() > 1 && format!("a{c}").escape_debug().eq(['a', c])
}

#[derive(Default)]
struct Ids {
    used: HashSet<String>,
    /// Last suffix tried for each slug, so many equal headings do not take quadratic time.
    suffixes: HashMap<String, usize>,
}

impl Ids {
    /// `None` for a heading made only of symbols, which has nothing to build an id from.
    fn unique(&mut self, slug: &str) -> Option<String> {
        if slug.is_empty() {
            return None;
        }
        let mut id = slug.to_owned();
        while self.used.contains(&id) {
            let suffix = self.suffixes.entry(slug.to_owned()).or_default();
            *suffix += 1;
            id = format!("{slug}-{suffix}");
        }
        self.used.insert(id.clone());
        Some(id)
    }
}
