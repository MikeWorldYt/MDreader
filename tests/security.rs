//! Checks each security layer on its own, because one failing must not be enough.

use std::path::{Path, PathBuf};

use mdreader::content::Content;
use mdreader::document::Document;
use mdreader::render;
use mdreader::view::navigation::{Decision, Shown, decide};
use mdreader::view::protocol::{Screen, respond};
use url::Url;
use wry::http::Uri;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn render_text(text: &str) -> String {
    render::document_page(Document::new("test.md", text), &|| true).html
}

fn content(page: &str) -> &str {
    let start = page.find("<main>").expect("page has a main element");
    &page[start..]
}

#[test]
fn hostile_document_keeps_no_active_content() {
    let page = render::page_for(Some(&fixture("hostile.md")), &|| true)
        .expect("page is wanted")
        .html;
    let content = content(&page).to_lowercase();
    for tag in [
        "script", "style", "meta", "base", "link", "iframe", "object", "embed", "form", "input",
        "button", "svg",
    ] {
        assert!(!content.contains(&format!("<{tag}")), "<{tag}> survived");
    }
    for attribute in [
        "onclick",
        "onerror",
        "onload",
        "onmouseover",
        "style=",
        "target=",
    ] {
        assert!(!content.contains(attribute), "{attribute} survived");
    }
    for scheme in ["javascript:", "vbscript:", "data:", "file:"] {
        assert!(
            !content.contains(&format!("href=\"{scheme}")),
            "{scheme} link survived"
        );
    }
}

#[test]
fn hostile_document_points_to_nothing_but_web_links() {
    let page = render::page_for(Some(&fixture("hostile.md")), &|| true)
        .expect("page is wanted")
        .html;
    let targets = |attribute: &str| -> Vec<String> {
        content(&page)
            .split(attribute)
            .skip(1)
            .filter_map(|rest| rest.split('"').next().map(str::to_owned))
            .collect()
    };
    assert_eq!(
        targets(" href=\""),
        ["https://example.com/", "https://evil.example/"]
    );
    for attribute in [
        " src=",
        " srcset=",
        " poster=",
        " data=",
        " ping=",
        " background=",
        " action=",
    ] {
        assert_eq!(targets(attribute), [""; 0], "{attribute} survived");
    }
    // Blocked images keep their description.
    for description in ["remote", "no scheme", "share", "file", "embedded"] {
        assert!(page.contains(&format!("alt=\"{description}\"")));
    }
}

#[test]
fn document_cannot_leave_the_main_element() {
    let page = render::page_for(Some(&fixture("hostile.md")), &|| true)
        .expect("page is wanted")
        .html;
    assert_eq!(page.matches("</main>").count(), 1);
    assert_eq!(page.matches("</body>").count(), 1);
    assert!(page.contains("Text after the closing tags."));
}

#[test]
fn code_blocks_stay_text() {
    let page = render_text("```\n<script>alert(1)</script>\n```");
    assert!(page.contains("&lt;script&gt;"));
    assert!(!page.contains("<script"));
}

#[test]
fn file_names_and_paths_are_escaped() {
    let page = render::document_page(Document::new("<script>x&.md", ""), &|| true).html;
    assert!(!page.contains("<script") && page.contains("&lt;script&gt;"));

    let page = render::page_for(Some(Path::new("C:/missing/<img src=x>&.md")), &|| true)
        .expect("page is wanted")
        .html;
    assert!(page.contains("Cannot open this file") && page.contains("href=\"/open\""));
    assert!(!page.contains("<img"));
}

#[test]
fn every_response_has_the_security_headers() {
    let hostile = Content::File(fixture("hostile.md"));
    for (address, status) in [
        ("mdreader://localhost/", 200),
        ("mdreader://localhost/?1", 404),
        ("mdreader://localhost/?", 404),
        ("mdreader://localhost/style.css", 200),
        ("mdreader://localhost/../Cargo.toml", 404),
        ("mdreader://localhost/img?p=C:/Windows/win.ini", 404),
        ("mdreader://localhost.evil.com/", 404),
        ("mdreader://evil.com/", 404),
    ] {
        let response = respond(&Uri::from_static(address), &hostile, &|| true);
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned()
        };
        assert_eq!(response.status(), status, "{address}");
        let policy = header("content-security-policy");
        assert!(policy.starts_with("default-src 'none';"), "{address}");
        assert!(!policy.contains("script-src"), "{address}");
        assert_eq!(header("x-content-type-options"), "nosniff", "{address}");
        assert_eq!(header("x-dns-prefetch-control"), "off", "{address}");
        assert_eq!(header("cache-control"), "no-store", "{address}");
    }
}

#[test]
fn pages_nobody_waits_for_are_not_rendered() {
    let uri = Uri::from_static("mdreader://localhost/");
    let response = respond(&uri, &Content::File(fixture("hostile.md")), &|| false);
    assert_eq!(response.status(), 404);
}

#[test]
fn only_screens_may_open_the_file_picker() {
    let is_screen = |file: Option<&str>| {
        let uri = Uri::from_static("mdreader://localhost/");
        let content = file.map_or(Content::Nothing, |file| Content::File(fixture(file)));
        let response = respond(&uri, &content, &|| true);
        response.extensions().get::<Screen>().is_some()
    };
    assert!(is_screen(None) && is_screen(Some("missing.md")));
    assert!(!is_screen(Some("hostile.md")));
}

#[test]
fn only_the_page_itself_may_be_navigated_to() {
    for url in [
        "http://mdreader.localhost/",
        "http://mdreader.localhost/#heading",
        "http://mdreader.localhost:80/",
    ] {
        assert_eq!(decide(url, Shown::Document), Decision::Allow, "{url}");
    }
    for url in [
        "http://user:pass@mdreader.localhost/",
        "http://mdreader.localhost:8080/",
        "https://mdreader.localhost/",
        "http://mdreader.localhost/style.css",
        "http://mdreader.localhost/?q=1",
        "http://mdreader.localhost//evil.com",
        "http://mdreader.localhost/img?p=a.svg",
        "http://mdreader.localhost/diagram?n=0",
        "http://mdreader.localhost/note",
        "http://mdreader.localhost/note?q=a.md",
        "http://mdreader.localhost/note/?p=a.md",
        "http://mdreader.localhost:8080/note?p=a.md",
        "https://mdreader.localhost/note?p=a.md",
        "mdreader://localhost/note?p=a.md",
        "ftp://example.com/",
        "file:///C:/Windows/win.ini",
        "file://server/share/a.md",
        "\\\\server\\share\\a.md",
        "javascript:alert(1)",
        "data:text/html,x",
        "about:blank",
        "ms-settings:",
        "not a url",
        "",
    ] {
        assert_eq!(decide(url, Shown::Document), Decision::Deny, "{url}");
        assert_eq!(decide(url, Shown::Screen), Decision::Deny, "{url}");
    }
}

#[test]
fn addresses_that_look_like_the_page_are_ordinary_web_links() {
    for url in [
        "https://example.com/a?b=c#d",
        "mailto:a@b.c",
        "http://mdreader.localhost.evil.com/note?p=a.md",
        "http://mdreader.localhost@evil.com/",
        "http://evil.com/#http://mdreader.localhost/",
        "http://xmdreader.localhost/open",
    ] {
        let expected = Decision::OpenWeb(Url::parse(url).expect("valid address"));
        assert_eq!(decide(url, Shown::Document), expected, "{url}");
        assert_eq!(decide(url, Shown::Screen), expected, "{url}");
    }
}

#[test]
fn note_links_carry_the_decoded_path() {
    let url = "http://mdreader.localhost/note?p=..%2Fa%20b/%C3%B1.md";
    assert_eq!(
        decide(url, Shown::Document),
        Decision::OpenNote("../a b/ñ.md".to_owned())
    );
    assert_eq!(decide(url, Shown::Screen), Decision::Deny);
}

#[test]
fn links_of_the_page_before_are_denied() {
    for url in [
        "http://mdreader.localhost/",
        "http://mdreader.localhost/#heading",
        "http://mdreader.localhost/#",
        "http://mdreader.localhost/note?p=a.md",
        "http://mdreader.localhost/open",
        "http://mdreader.localhost/edit",
        "http://mdreader.localhost/edit?n=1",
        "http://mdreader.localhost/view",
    ] {
        assert_eq!(decide(url, Shown::OldPage), Decision::Deny, "{url}");
    }
}

#[test]
fn a_document_cannot_open_the_file_picker() {
    let url = "http://mdreader.localhost/open";
    assert_eq!(decide(url, Shown::Screen), Decision::OpenFile);
    assert_eq!(decide(url, Shown::Document), Decision::Deny);
}

#[test]
fn additions_to_the_allowlist_stay_narrow() {
    let page = render_text(
        "<input value=\"a\"><input type=\"text\"><INPUT type=checkbox>\n\n- [x] done\n\n\
         <table><tr><td style=\"text-align:right;position:fixed;background:url(//evil)\">\
         x</td></tr></table>\n\n\
         <p class=\"screen notice\" id=\"kept\" style=\"text-align:right\">y</p>\n\n\
         <a href=\"ms-settings:\">z</a> <a href=\"tel:1\">z</a> <a href=\"mailto:a@b.c\">m</a>",
    );
    assert_eq!(page.matches("<input").count(), 1, "{page}");
    assert!(page.contains("disabled=\"\"") && page.contains("type=\"checkbox\""));
    assert!(page.contains("<td style=\"text-align:right\">"), "{page}");
    assert!(page.contains("id=\"kept\""));
    for removed in [
        "position",
        "evil",
        "screen",
        "notice",
        "ms-settings",
        "tel:",
    ] {
        assert!(!page.contains(removed), "{removed} survived\n{page}");
    }
    assert_eq!(page.matches("style=").count(), 1);
    assert!(page.contains("href=\"mailto:a@b.c\""));
}

#[test]
fn hostile_content_stays_text_in_mdx_and_front_matter() {
    let hostile = "</code></pre><script>alert(1)</script><img src=x onerror=alert(2)>";
    for text in [
        format!("---\ntitle: {hostile}\n---\n"),
        format!("<Name>{hostile}</Name>"),
        format!("- a\n\n  <div>{hostile}</div>"),
        format!("export const a = `{hostile}`"),
    ] {
        let page = render::document_page(Document::new("test.mdx", text), &|| true).html;
        assert!(
            !page.contains("<script") && !page.contains("<img"),
            "{page}"
        );
        assert!(page.contains("alert(1)"), "{page}");
    }
}
