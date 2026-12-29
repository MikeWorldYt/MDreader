//! Checks where links lead and what they tell the reader about it.

use std::path::Path;

use mdreader::document::Document;
use mdreader::render;

/// Renders `text` as if it were `tests/fixtures/links.md`.
fn content(text: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/links.md");
    let page = render::document_page(Document::new(path, text), &|| true).html;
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

#[test]
fn named_anchors_are_targets() {
    for (written, expected) in [
        ("<a name=\"top\"></a>", "<a id=\"top\""),
        ("<A NAME=top></A>", "<a id=\"top\""),
        ("<a name='x' id=\"y\"></a>", "<a id=\"y\""),
        (
            "<a name='\"><img src=x>'></a>",
            "<a id=\"&quot;&gt;&lt;img src=x&gt;\"",
        ),
    ] {
        let page = content(written);
        assert!(page.contains(expected), "{written}\n{page}");
        assert!(!page.contains("name=") && !page.contains("<img"), "{page}");
    }
}

#[test]
fn tooltips_always_show_the_real_address() {
    for (written, expected) in [
        ("[a](https://e.com \"T\")", "title=\"https://e.com/\nT\""),
        (
            "<a href=\"https://e.com/ñ\">a</a>",
            "title=\"https://e.com/%C3%B1\"",
        ),
        (
            "<a class=\"x\" title='https://good.com' href=https://e.com>a</a>",
            "title=\"https://e.com/\nhttps://good.com\"",
        ),
        (
            "<a href=\"https://good.com&#10;.e.com\">a</a>",
            "href=\"https://good.com.e.com/\" title=\"https://good.com.e.com/\"",
        ),
        (
            "<a href=\"https://e.com/\" href=\"https://good.com\">a</a>",
            "href=\"https://e.com/\" title=\"https://e.com/\"",
        ),
        ("[a](notes/b.md#c \"T\")", "title=\"notes/b.md#c\nT\""),
        ("[a](report.pdf \"T\")", "title=\"report.pdf\nT\""),
        ("[a](C:\\\\b.md)", "title=\"C:\\b.md\""),
        ("[a](https://[x)", "title=\"https://[x\""),
        ("<a title=\"T\">a</a>", "<a title=\"T\""),
    ] {
        let page = content(written);
        assert!(page.contains(expected), "{written}\n{page}");
    }
}

#[test]
fn nothing_inside_a_link_hides_its_tooltip() {
    let page = content(
        "[![a](images/photo.png \"https://good.com\")](https://e.com)\n\
         <a href=\"https://e.com\"><b title=\"https://good.com\" lang=\"es\">b</b></a>\n\
         <b title=\"kept\">c</b>",
    );
    assert!(!page.contains("good.com"), "{page}");
    assert_eq!(
        page.matches("title=\"https://e.com/\"").count(),
        2,
        "{page}"
    );
    assert!(page.contains("<b lang=\"es\">b</b>") && page.contains("title=\"kept\""));
}

#[test]
fn links_to_a_place_in_the_same_file_stay_in_the_window() {
    for written in [
        "links.md#a%20b",
        "./LINKS.md#a%20b",
        "notes/../links.md?x#a%20b",
        r"..\\fixtures\links.md#a%20b",
    ] {
        let page = content(&format!("[a]({written})"));
        assert!(page.contains("href=\"#a%20b\""), "{written}\n{page}");
    }
    for (written, expected) in [
        ("links.md", "href=\"/note?p=links.md\""),
        ("notes/links.md#a", "href=\"/note?p=notes/links.md\""),
        ("../links.md#a", "href=\"/note?p=../links.md\""),
        ("links.mdx#a", "href=\"/note?p=links.mdx\""),
    ] {
        let page = content(&format!("[a]({written})"));
        assert!(page.contains(expected), "{written}\n{page}");
    }
}
