//! Turns a file into the final HTML page: the document, or a screen explaining its absence.

mod anchors;
mod dollars;
mod figures;
mod footnotes;
mod formula_text;
mod front_matter;
mod headings;
mod images;
mod links;
mod markdown;
mod mdx;
mod nesting;
mod page;
mod raw_tags;
mod sanitize;
mod tags;

use std::path::Path;

pub use page::Page;

use crate::document::{Document, Notice, load};
use crate::drawing::IsWanted;

/// About one second in a release build, the longest the window waits for its first page.
const MAX_FORMATTED: usize = 2 * 1024 * 1024;

/// Reads the file on every call, which is what makes F5 a reload from disk.
/// Returns `None` when `is_wanted` turns false while the file is read.
pub fn page_for(path: Option<&Path>, is_wanted: IsWanted) -> Option<Page> {
    let Some(path) = path else {
        return Some(page::empty());
    };
    let document = load(path);
    is_wanted().then(|| match document {
        Ok(document) => document_page(document, is_wanted),
        Err(error) => page::error(path, &error),
    })
}

/// Figures that are not drawn yet when `is_wanted` turns false are left as code.
pub fn document_page(mut document: Document, is_wanted: IsWanted) -> Page {
    if document.text().trim().is_empty() {
        return page::empty_file(&document);
    }
    if document.text().len() > MAX_FORMATTED {
        document.add_notice(Notice::TooLargeToFormat);
        return page::plain_text(&document);
    }
    let (html, mut figures) = markdown::to_html(document.text(), document.is_mdx(), is_wanted);
    match sanitize::clean(&html, &document) {
        Some(content) => {
            let mut page = page::document(&document, &figures.insert(&content));
            page.diagrams = figures.into_diagrams();
            page
        }
        None => {
            document.add_notice(Notice::TooDeeplyNested);
            page::plain_text(&document)
        }
    }
}
