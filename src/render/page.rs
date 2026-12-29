//! The page around the content, and the screens shown when there is no content.

use std::path::Path;

use ammonia::clean_text;

use crate::document::{LoadError, display_name};

/// `content` must already be sanitised.
pub fn document(name: &str, content: &str) -> String {
    shell(name, &format!("<main>\n{content}</main>"))
}

/// `notice` explains why the file is not formatted.
pub fn plain_text(name: &str, text: &str, notice: &str) -> String {
    let (notice, text) = (escape(notice), escape(text));
    // HTML ignores a line break right after <pre>, so one is added to keep the file's own.
    document(
        name,
        &format!("<p class=\"notice\">{notice}</p>\n<pre>\n{text}</pre>\n"),
    )
}

pub fn empty() -> String {
    shell(
        "MDreader",
        "<main class=\"screen\">\n<h1>No file open</h1>\n\
         <p><a class=\"button\" href=\"/open\">Open file</a></p>\n\
         <p class=\"hint\">Ctrl+O</p>\n</main>",
    )
}

pub fn error(path: &Path, error: &LoadError) -> String {
    let location = escape(&path.to_string_lossy());
    let reason = escape(&error.to_string());
    shell(
        &display_name(path),
        &format!(
            "<main class=\"screen\">\n<h1>Cannot open this file</h1>\n\
             <p class=\"path\">{location}</p>\n<p>{reason}</p>\n\
             <p class=\"hint\">Press F5 to try again.</p>\n</main>"
        ),
    )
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
