//! Removes everything active from HTML. Must be the last step before the page shell,
//! because Markdown files are untrusted and may contain raw HTML.

use std::collections::HashSet;

use ammonia::Builder;

use super::{anchors, links, nesting};
use crate::document::local_path::Folder;

/// Exactly what the Markdown parser writes for task lists. Any other `<input>` is removed.
const CHECKBOXES: &[&str] = &[
    "<input disabled=\"\" type=\"checkbox\"/>",
    "<input disabled=\"\" type=\"checkbox\" checked=\"\"/>",
];

const CLASSES: &[(&str, &[&str])] = &[
    ("a", &["footnote-back"]),
    (
        "blockquote",
        &[
            "markdown-alert-note",
            "markdown-alert-tip",
            "markdown-alert-important",
            "markdown-alert-warning",
            "markdown-alert-caution",
        ],
    ),
    ("details", &["metadata"]),
    ("div", &["footnotes"]),
    ("p", &["alert-title"]),
    ("pre", &["mdx"]),
    ("sup", &["footnote-reference"]),
];

/// Local images are looked for in `folder`, the folder of the document.
/// Returns `None` when the HTML is nested too deeply to be parsed in reasonable time.
pub fn clean(html: &str, folder: Option<Folder>) -> Option<String> {
    let tags = document_tags();
    let balanced = nesting::balance(html, |name, source| {
        tags.contains(name) || CHECKBOXES.contains(&source)
    })?;
    let mut builder = builder();
    let links = links::Rewriter::new(folder);
    builder.attribute_filter(move |_, name, value| links.attribute(name, value));
    let html = anchors::complete(&balanced);
    Some(builder.clean(&html).to_string())
}

/// Tags a document may use in raw HTML.
pub fn document_tags() -> HashSet<&'static str> {
    Builder::default().clone_tags()
}

fn builder() -> Builder<'static> {
    let mut builder = Builder::default();
    builder
        .add_tags(["input"])
        .add_tag_attributes("input", ["checked"])
        .set_tag_attribute_value("input", "type", "checkbox")
        .set_tag_attribute_value("input", "disabled", "")
        .add_generic_attributes(["id"])
        .add_tag_attributes("td", ["style"])
        .add_tag_attributes("th", ["style"])
        .filter_style_properties(HashSet::from(["text-align"]))
        .url_schemes(HashSet::from(["http", "https", "mailto"]));
    for (tag, classes) in CLASSES {
        builder.add_allowed_classes(*tag, *classes);
    }
    builder
}
