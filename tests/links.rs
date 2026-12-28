//! Checks where links lead and what they tell the reader about it.

use std::path::Path;

use mdreader::document::Document;
use mdreader::render;

/// Renders `text` as if it were `tests/fixtures/links.md`.
fn content(text: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/links.md");
    let page = render::document_page(Document::new(path, text));
    let start = page.find("<main>").expect("page has a main element");
    page[start..].to_owned()
}

#[test]
fn names_escaped_as_windows_1252_are_found() {
    let page = content("[a](notes/a%F1o.md) ![b](images/a%F1o%20nuevo.jpg)");
    assert!(
        page.contains("href=\"/note?p=notes/a%C3%B1o.md\""),
        "{page}"
    );
    assert!(
        page.contains("src=\"/img?p=images/a%C3%B1o%20nuevo.jpg\""),
        "{page}"
    );
    for hostile in [
        "%5C%5Cserver%5Cshare%5C%F1.md",
        "%2F%2Fserver/%F1.md",
        "%F1.txt%3A.md",
        "nul.%F1.md",
        "%81.md",
        "%F1%00.md",
    ] {
        let page = content(&format!("[a]({hostile})"));
        assert!(!page.contains("href="), "{hostile}\n{page}");
    }
}
