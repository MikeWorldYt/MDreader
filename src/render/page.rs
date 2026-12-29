//! The page around the content, and the screens shown when there is no content.

use std::path::Path;

use ammonia::clean_text;
use pulldown_cmark::{Event, html};

use crate::document::{Document, LoadError, Notice, display_name};
use crate::local_url;

/// Symbols take up to five bytes in HTML, so a file can be far smaller than its page.
const MAX_PLAIN_TEXT: u64 = 200 * 1024 * 1024;

pub struct Page {
    pub html: String,
    /// Shown instead of a document, with a button that opens the file picker.
    pub is_screen: bool,
    /// SVG images; the page refers to them by position.
    pub diagrams: Vec<String>,
}

/// `content` must already be sanitised.
pub fn document(document: &Document, content: &str) -> Page {
    let notices: String = document
        .notices()
        .iter()
        .map(|notice| format!("<p class=\"notice\">{}</p>\n", escape(&notice.to_string())))
        .collect();
    Page {
        html: shell(
            &document.name(),
            &format!("{}<main>\n{notices}{content}</main>", edit_link(document)),
        ),
        is_screen: false,
        diagrams: Vec::new(),
    }
}

/// For files that cannot be formatted; a notice in the document says why.
pub fn plain_text(source: &Document) -> Page {
    let size = escaped_size(source.text());
    if size > MAX_PLAIN_TEXT {
        let too_large = LoadError::TooLargeToShow(size, MAX_PLAIN_TEXT);
        return error(source.path(), &too_large);
    }
    // HTML ignores a line break right after <pre>, so one is added to keep the file's own.
    let content = format!(
        "<pre class=\"plain\">\n{}</pre>\n",
        escape_text(source.text())
    );
    document(source, &content)
}

/// The text box is read-only until `view` reads it for the first time.
pub fn editor(document: &Document) -> Page {
    let name = document.name();
    // HTML ignores a line break right after <textarea> too.
    let body = format!(
        "<a class=\"mode\" href=\"{}\" title=\"Ctrl+E\">View</a>\n\
         <textarea readonly autofocus spellcheck=\"false\" autocomplete=\"off\" \
         aria-label=\"Text of the file\">\n{}</textarea>",
        local_url::VIEW,
        escape_text(document.text())
    );
    Page {
        html: shell(&name, &body),
        is_screen: false,
        diagrams: Vec::new(),
    }
}

/// Left out when the file cannot be edited.
fn edit_link(document: &Document) -> String {
    let is_refused = |notice| matches!(notice, &Notice::Damaged | &Notice::TooLargeToFormat);
    if document.notices().iter().any(is_refused) {
        return String::new();
    }
    let address = local_url::EDITOR;
    format!("<a class=\"mode\" href=\"{address}\" title=\"Ctrl+E\">Edit</a>\n")
}

fn escaped_size(text: &str) -> u64 {
    let sizes = text.bytes().map(|byte| match byte {
        b'&' => "&amp;".len() as u64,
        b'<' | b'>' => "&lt;".len() as u64,
        _ => 1,
    });
    sizes.sum()
}

pub fn empty_file(document: &Document) -> Page {
    Page {
        html: shell(
            &document.name(),
            &format!(
                "{}<main class=\"screen\">\n<h1>This file is empty.</h1>\n</main>",
                edit_link(document)
            ),
        ),
        is_screen: false,
        diagrams: Vec::new(),
    }
}

pub fn empty() -> Page {
    screen("MDreader", "<h1>No file open</h1>\n")
}

pub fn error(path: &Path, error: &LoadError) -> Page {
    let location = escape(&path.to_string_lossy());
    let reason = escape(&error.to_string());
    screen(
        &display_name(path),
        &format!(
            "<h1>Cannot open this file</h1>\n\
             <p class=\"path\">{location}</p>\n<p>{reason}</p>\n\
             <p class=\"hint\">Press F5 to try again.</p>\n"
        ),
    )
}

fn screen(title: &str, message: &str) -> Page {
    let body = format!(
        "<main class=\"screen\">\n{message}\
         <p><a class=\"button\" href=\"/open\">Open file</a></p>\n\
         <p class=\"hint\">Ctrl+O</p>\n</main>"
    );
    Page {
        html: shell(title, &body),
        is_screen: true,
        diagrams: Vec::new(),
    }
}

fn shell(title: &str, body: &str) -> String {
    let title = escape(title);
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"color-scheme\" content=\"light dark\">\n<title>{title}</title>\n\
         <link rel=\"stylesheet\" href=\"/style.css\">\n</head>\n<body>\n{body}\n</body>\n</html>\n"
    )
}

/// Unlike `escape`, leaves spaces alone, which would double the size of a large page.
fn escape_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    html::push_html(&mut escaped, std::iter::once(Event::Text(text.into())));
    escaped
}

pub fn escape(text: &str) -> String {
    clean_text(text)
}
