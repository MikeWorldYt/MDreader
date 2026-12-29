//! Checks that Markdown comes out as the expected HTML.

use std::path::Path;

use mdreader::document::Document;
use mdreader::render;

fn render_fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    render::page_for(Some(&path), &|| true)
        .expect("page is wanted")
        .html
}

fn render_text(text: &str) -> String {
    render::document_page(Document::new("test.md", text), &|| true).html
}

fn assert_contains(page: &str, parts: &[&str]) {
    for expected in parts {
        assert!(page.contains(expected), "missing: {expected}\n{page}");
    }
}

#[test]
fn basic_markdown_is_formatted() {
    assert_contains(
        &render_fixture("basic.md"),
        &[
            "<title>basic.md</title>",
            "<h1 id=\"basic-document\">Basic document</h1>",
            "<p>A paragraph with <em>emphasis</em>, <strong>strong</strong>, <code>code</code> \
             and accents: canción, ñ.</p>",
            "<ul>\n<li>first item</li>\n<li>second item</li>\n</ul>",
            "<blockquote>\n<p>A quote.</p>\n</blockquote>",
            "&lt;b&gt;not bold&lt;/b&gt;",
        ],
    );
}

#[test]
fn windows_line_endings_render_like_unix_ones() {
    let unix = "---\ntitle: A\n---\n\n> [!NOTE]\n> Text\n\n```\ncode\n```\n";
    assert_eq!(render_text(&unix.replace('\n', "\r\n")), render_text(unix));
}

#[test]
fn extended_markdown_is_formatted() {
    let page = render_fixture("sample.md");
    assert_contains(
        &page,
        &[
            "<main>\n<details class=\"metadata\">\n<summary>Metadata</summary>\n\
             <pre><code>title: Backup guide\nauthor: Ana Muñoz\ntags: [backup, windows]\n\
             </code></pre>\n</details>\n<h1",
            "<del><code>xcopy</code></del>",
            "<th style=\"text-align:right\">Default</th>",
            "<td style=\"text-align:center\">yes</td>",
            "<th>Code</th>",
            "<h3 id=\"options\">Options</h3>",
            "<h3 id=\"options-1\">Options</h3>",
            "<summary>Why not a cloud folder?</summary>\n<p>A cloud folder is <em>",
        ],
    );
    for (class, title) in [
        ("note", "Note"),
        ("tip", "Tip"),
        ("important", "Important"),
        ("warning", "Warning"),
        ("caution", "Caution"),
    ] {
        let expected = format!(
            "<blockquote class=\"markdown-alert-{class}\">\n<p class=\"alert-title\">{title}</p>\n<p>"
        );
        assert_contains(&page, &[&expected]);
    }
    assert_eq!(page.matches("<input").count(), 6);
    assert_eq!(page.matches("disabled=\"\"").count(), 6);
    assert_eq!(page.matches("checked=\"\"").count(), 2);
}

#[test]
fn footnotes_are_numbered_by_reference_and_linked_both_ways() {
    let page = render_text(
        "[^b]: Second, see [^c].\n[^unused]: Unused.\n[^c]: Third.\n[^A]: First.\n\n\
         # Title[^a]\n\nText[^b] again[^a] and [^missing].",
    );
    let position = |text: &str| {
        page.find(text)
            .unwrap_or_else(|| panic!("no {text}\n{page}"))
    };
    assert!(position("First.") < position("Second, see"));
    assert!(position("Second, see") < position("Third."));
    assert!(position("Third.") < position("Unused."));
    assert_contains(
        &page,
        &[
            "<h1 id=\"title\">",
            "id=\"fnref:1\" href=\"#fn:1\"",
            "id=\"fnref:1-2\" href=\"#fn:1\"",
            "id=\"fnref:3\" href=\"#fn:3\"",
            "<li id=\"fn:4\">\n<p>Unused.</p>",
            "href=\"#fnref:1\"",
            "[^missing]",
        ],
    );
    assert!(!page.contains("#fnref:4"));
}

#[test]
fn heading_ids_are_unique_and_written_as_on_github() {
    let page = render_text(
        "# Año Nuevo: `C++` & más\n\n# a\n\n# a\n\n# a-1\n\n# a\n\n# !!!\n\n\
         Setext *two*\nlines\n===\n\n# snake_case <b>x</b>\n\n\
         # An\u{303}o हिन्दी",
    );
    let ids: Vec<&str> = page
        .split("<h1")
        .skip(1)
        .map(|heading| {
            heading
                .strip_prefix(" id=\"")
                .and_then(|rest| rest.split('"').next())
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(
        ids,
        [
            "año-nuevo-c--más",
            "a",
            "a-1",
            "a-1-1",
            "a-2",
            "",
            "setext-two-lines",
            "snake_case-x",
            "an\u{303}o-हिन्दी"
        ]
    );
}

#[test]
fn every_link_inside_the_samples_has_a_target() {
    for name in ["sample.md", "sample.mdx"] {
        let page = render_fixture(name);
        let targets: Vec<&str> = page
            .split("href=\"#")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert!(!targets.is_empty());
        for target in targets {
            let id = format!("id=\"{target}\"");
            assert_eq!(page.matches(&id).count(), 1, "{name}: {target}");
        }
    }
}

#[test]
fn front_matter_is_only_recognised_at_the_top() {
    for text in [
        "---\r\ntitle: <b>x</b>\r\n---\r\nBody",
        "---\ntitle: <b>x</b>\n...\nBody",
        "---\ntitle: <b>x</b>\n\nmore: 1\n---",
    ] {
        let page = render_text(text);
        assert_contains(
            &page,
            &["class=\"metadata\"", "title: &lt;b&gt;x&lt;/b&gt;"],
        );
    }
    for text in [
        "Body\n\n---\ntitle: x\n---\n",
        "---\n\nText between rules\n\n---\n",
        "---\ntitle: never closed\n",
        "---\n---\n",
        " ---\ntitle: x\n---\n",
        "---",
        "",
    ] {
        assert!(!render_text(text).contains("metadata"), "{text}");
    }
}

#[test]
fn raw_text_tags_are_shown_and_hide_nothing() {
    for tag in ["style", "script", "title", "textarea", "STYLE"] {
        for text in [
            format!("Use the <{tag}> tag here.\n\n*after*"),
            format!("Close it with </{tag}>.\n\n*after*"),
            format!("# The <{tag} a=\"b\"> tag\n\n*after*"),
            format!("- <div><{tag}>a <b\n\n*after*"),
            format!("<div>\n<{tag}>a <b> c</{tag}>\n</div>\n\n*after*"),
        ] {
            let page = render_text(&text);
            let content = page.split("<main>").nth(1).unwrap_or_default();
            assert!(content.contains("<em>after</em>"), "{text}\n{page}");
            assert!(content.contains("&lt;"), "{text}\n{page}");
            assert!(!content.contains(&format!("<{tag}")), "{text}\n{page}");
        }
    }
    let page = render_text("<style> is a tag.\n\nSee <https://example.com>.\n\nLast");
    assert_contains(
        &page,
        &["<pre><code>&lt;style&gt; is a tag.\n\nSee &lt;https://example.com&gt;.\n\nLast"],
    );
    let page = render_text("<div title=\"\n\nStill *here*");
    assert_contains(&page, &["&lt;div title=", "Still <em>here</em>"]);
}

#[test]
fn odd_files_are_shown_with_a_notice_or_a_reason() {
    let notice = "<main>\n<p class=\"notice\">Not&#32;valid&#32;UTF-8.";
    let page = render_fixture("invalid-utf8.md");
    assert_contains(&page, &[notice, "Bad</h1>", "<p>Café</p>"]);

    let page = render_fixture("utf16.md");
    assert_contains(&page, &["UTF-16</h1>", "<p>Canción, 日本語.</p>"]);
    assert!(!page.contains("class=\"notice\""));

    let page = render_fixture("binary.md");
    assert_contains(
        &page,
        &["Cannot open this file", "look&#32;like&#32;a&#32;text"],
    );

    for text in ["", " \n\t\r\n"] {
        assert_contains(&render_text(text), &["<h1>This file is empty.</h1>"]);
    }
}

#[test]
fn large_files_are_shown_as_plain_text() {
    let text = "*a* <b> & canción\n".repeat(120_000);
    let page = render_text(&text);
    assert_contains(
        &page,
        &[
            "Too&#32;large",
            "<pre class=\"plain\">\n*a* &lt;b&gt; &amp; canción\n",
        ],
    );
    assert_eq!(page.matches("canción").count(), 120_000);
    assert!(!page.contains("<em>"));
}

#[test]
fn files_that_grow_too_much_in_html_are_refused() {
    let megabyte = 1024 * 1024;
    let page = render_text(&"&".repeat(41 * megabyte));
    assert!(page.len() < 2_000 && page.contains("Cannot open this file"));
    assert!(page.contains("205&#32;MB"), "{page}");
    assert!(render_text(&"&".repeat(39 * megabyte)).len() > 195 * megabyte);
}

#[test]
fn unclosed_comments_are_shown_and_hide_nothing() {
    for text in [
        "<div>\n<!-- note\n\nmore -->\n</div>\n\n*after*",
        "<div>\n<?note\n\nmore\n</div>\n\n*after*",
        "<div><!-- note\n\n*after*",
        "- <!-- note\n\n*after*",
        "> <!-- note\n\n*after*",
    ] {
        let page = render_text(text);
        assert_contains(&page, &["note", "<em>after</em>"]);
    }
    let page = render_text("First\n\n<!-- never closed\n\nLast > line");
    assert_contains(&page, &["&lt;!-- never closed\n\nLast &gt; line"]);

    let page = render_text("<div>\n<!-- hidden\nnote > --> shown\n</div>\n\n<!-- a\n\nb -->");
    assert!(page.contains("shown") && !page.contains("hidden") && !page.contains("&lt;!--"));
}

#[test]
fn unreferenced_footnotes_that_cite_each_other_are_shown_once() {
    let page = render_text("Text\n\n[^a]: Self[^a].\n\n[^b]: Left[^c].\n\n[^c]: Right[^b].");
    assert_eq!(page.matches("<li id=\"fn:").count(), 3, "{page}");
    for (number, word) in [(1, "Self"), (2, "Left"), (3, "Right")] {
        let item = format!("<li id=\"fn:{number}\">\n<p>{word}<sup");
        assert_eq!(page.matches(&item).count(), 1, "{page}");
    }
    assert_contains(
        &page,
        &["href=\"#fn:1\"", "href=\"#fn:2\"", "href=\"#fn:3\""],
    );
}
