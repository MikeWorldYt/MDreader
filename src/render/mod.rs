//! Turns a file into the final HTML page: the document, or a screen explaining its absence.

mod footnotes;
mod front_matter;
mod headings;
mod markdown;
mod mdx;
mod nesting;
mod page;
mod raw_tags;
mod sanitize;
mod tags;

use std::path::Path;

use crate::document::{Document, Notice, load};

/// Reads the file on every call, which is what makes F5 a reload from disk.
pub fn page_for(path: Option<&Path>) -> String {
    let Some(path) = path else {
        return page::empty();
    };
    match load(path) {
        Ok(document) => document_page(document),
        Err(error) => page::error(path, &error),
    }
}

pub fn document_page(mut document: Document) -> String {
    let html = markdown::to_html(document.text(), document.is_mdx());
    match sanitize::clean(&html) {
        Some(content) => page::document(&document, &content),
        None => {
            document.add_notice(Notice::TooDeeplyNested);
            page::plain_text(&document)
        }
    }
}
