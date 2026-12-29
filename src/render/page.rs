//! The page around the content, and the screens shown when there is no content.

use std::path::Path;

use ammonia::clean_text;
use pulldown_cmark::{Event, html};

use crate::document::{Document, LoadError, display_name};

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
            &format!("<main>\n{notices}{content}</main>"),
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
    let mut content = "<pre class=\"plain\">\n".to_owned();
    // `escape` also encodes spaces, which doubles the size of a large page.
    let text = Event::Text(source.text().into());
    html::push_html(&mut content, std::iter::once(text));
    content.push_str("</pre>\n");
    document(source, &content)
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
            "<main class=\"screen\">\n<h1>This file is empty.</h1>\n</main>",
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

pub fn escape(text: &str) -> String {
    clean_text(text)
}
