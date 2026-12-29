//! Checks the MDX rule: code is shown as code, and no line of the file is lost.

use std::fs;
use std::path::{Path, PathBuf};

use mdreader::document::Document;
use mdreader::render;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn render_named(name: &str, text: &str) -> String {
    render::document_page(Document::new(name, text), &|| true).html
}

fn render_mdx(text: &str) -> String {
    render_named("test.MDX", text)
}

/// The text a reader sees, without tags.
fn visible_text(page: &str) -> String {
    let body = page.split("<main>").nth(1).unwrap_or_default();
    let text: String = body
        .split('<')
        .map(|part| part.split_once('>').map_or(part, |(_, text)| text))
        .collect();
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

fn code_block(code: &str) -> String {
    let code = code
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!("<pre class=\"mdx\"><code>{code}\n</code></pre>")
}

fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Removes the parts of a line that Markdown turns into structure instead of text.
fn without_markers(line: &str) -> &str {
    let line = line.trim_start_matches(['>', ' ', '-']);
    ["1. ", "[^1]:", "[x]"]
        .iter()
        .find_map(|marker| line.strip_prefix(marker))
        .unwrap_or(line)
}

#[test]
fn no_line_of_the_fixtures_is_lost() {
    for name in ["sample.mdx", "edge-cases.mdx"] {
        let source = fs::read_to_string(fixture(name)).expect("fixture is readable");
        let page = render::page_for(Some(&fixture(name)), &|| true)
            .expect("page is wanted")
            .html;
        let text = visible_text(&page);
        let text_letters = letters(&text);
        for line in source.lines().map(without_markers) {
            if line.starts_with("```") || line.starts_with("~~~") {
                continue;
            }
            // Link targets are in the page, but not in its visible text.
            let line = line.replace("(#props)", "");
            let found = text.contains(line.trim()) || text_letters.contains(&letters(&line));
            assert!(found, "{name} lost: {line}\n{text}");
        }
    }
}

#[test]
fn module_blocks_end_at_a_blank_line_with_balanced_brackets() {
    let export = "export const a = {\n  b: [\n\n    1,\n\n  ],\n}";
    let page = render_mdx(&format!("{export}\n\n*after*"));
    assert!(page.contains(&code_block(export)), "{page}");
    assert!(page.contains("<em>after</em>"));

    let page = render_mdx("export const a = '('\n\n*after*");
    assert!(page.contains("<em>after</em>"), "{page}");
}

#[test]
fn code_blocks_start_only_at_module_words_and_components() {
    for code in [
        "import a from 'a'",
        "import 'a.css'",
        "export * from 'a'",
        "<Name>",
        "</Name>",
        "<a.B />",
        "<UI.Button />",
        "<>",
        "</>",
        "{value}",
        "  <Indented />",
        "<div style={{ a: 1 }}>x</div>",
        "<!-- comment -->",
        "<script>\n\nalert(1)\n</script>",
    ] {
        let page = render_mdx(&format!("before\n\n{code}\n\n*after*"));
        let text = visible_text(&page);
        assert!(text.contains(code.trim()), "{code}\n{page}");
        assert!(page.contains("<em>after</em>"), "{code}\n{page}");
    }
    for text in ["important", "exports", "<https://example.com>", "a {b} c"] {
        let page = render_mdx(text);
        assert!(!page.contains("class=\"mdx\""), "{text}\n{page}");
    }
}

#[test]
fn fences_are_left_alone_and_cannot_be_escaped() {
    for text in [
        "```\nimport a\n\n<B />\n```",
        "~~~~\n```\n\n<B />\n~~~\n\n<B />\n~~~~",
        "> ```\n> <B />\n>\n> <B />\n> ```",
        "1. ```\n   <B />\n\n   <B />\n   ```",
    ] {
        let page = render_mdx(text);
        assert!(!page.contains("class=\"mdx\""), "{text}\n{page}");
        assert!(!page.contains("mdreader-mdx"), "{text}\n{page}");
    }
    let code = "<A>\n````\n```\n<script>x</script>\n</A>";
    let page = render_mdx(&format!("{code}\n\n*after*"));
    assert!(page.contains(&code_block(code)), "{page}");
    assert!(page.contains("<em>after</em>"));
}

#[test]
fn inline_tags_become_code_and_plain_html_is_kept() {
    let page = render_mdx("Press <Kbd>**X**</Kbd> or <kbd>Y</kbd>.");
    assert!(page.contains(
        "Press <code>&lt;Kbd&gt;</code><strong>X</strong><code>&lt;/Kbd&gt;</code> \
         or <kbd>Y</kbd>."
    ));
}

#[test]
fn the_rule_applies_only_to_mdx_files() {
    let page = render_named("test.md", "import taxes\n\n{x}\n\n```mdreader-mdx\ny\n```");
    assert!(page.contains("<p>import taxes</p>\n<p>{x}</p>"));
    assert!(!page.contains("class=\"mdx\""));
}

#[test]
fn line_endings_do_not_matter() {
    let source = fs::read_to_string(fixture("sample.mdx")).expect("fixture is readable");
    let unix = source.replace("\r\n", "\n");
    let windows = unix.replace('\n', "\r\n");
    let blocks = |text: &str| render_mdx(text).matches("<pre class=\"mdx\">").count();
    assert_eq!(blocks(&unix), blocks(&windows));
    assert_eq!(blocks(&unix), 10);
}

#[test]
fn component_blocks_continue_through_their_code_fences() {
    for code in [
        "<Tab>\n```js\na\n\n*b*\n```\n</Tab>",
        "<Tab>\n      ~~~~\n      a\n\n      ~~~\n\n      ~~~~\n</Tab>",
        "<Tab>\n- ```\n  a\n\n  ```\n~~~\n\n~~~\n</Tab>",
    ] {
        let page = render_mdx(&format!("{code}\n\n*after*"));
        assert!(page.contains(&code_block(code)), "{page}");
        assert!(page.contains("<em>after</em>"), "{page}");
    }
    let page = render_mdx("<Tab>\n~~~js\n</Tab>\n\n*after*");
    assert!(page.contains(&code_block("<Tab>\n~~~js\n</Tab>")), "{page}");
    assert!(page.contains("<em>after</em>"), "{page}");
}

#[test]
fn no_generated_fence_is_shown_inside_html_blocks() {
    for (start, end) in [
        ("<!--", "-->"),
        ("<pre>", "</pre>"),
        ("<PRE class=\"a\">", "</pre>"),
        ("<script>", "</script>"),
        ("<style", "</style>"),
        ("<textarea>", "</textarea>"),
        ("<?php", "?>"),
        ("<!-- never closed", ""),
    ] {
        let html = format!("{start}\n\n<Name />\n\nimport a\n\n{{b}}\n{end}");
        let quoted = html.replace('\n', "\n> ");
        let listed = html.replace('\n', "\n  ");
        for text in [html, format!("> {quoted}\n"), format!("- {listed}\n")] {
            let page = render_mdx(&format!("before\n{text}\n\n<After />\n\n*after*"));
            let visible = visible_text(&page);
            assert!(!page.contains("mdreader-mdx"), "{text}\n{page}");
            assert!(!page.contains("```"), "{text}\n{page}");
            for part in [start, "<Name />", "import a", "{b}", end, "<After />"] {
                assert!(visible.contains(part), "{text}\n{page}");
            }
            let is_closed = !end.is_empty() || !text.starts_with('<');
            assert_eq!(page.contains("<em>after</em>"), is_closed, "{text}\n{page}");
        }
    }
}

#[test]
fn inline_jsx_does_not_enter_heading_ids() {
    let page = render_mdx("# Button <Badge text=\"new\" />\n\n# `<Tab>` element");
    assert!(page.contains("<h1 id=\"button\">Button <code>"), "{page}");
    assert!(page.contains("<h1 id=\"tab-element\">"), "{page}");

    let page = render_mdx("![A <Name /> b](a.png)");
    assert!(page.contains("alt=\"A &lt;Name /&gt; b\""), "{page}");
}
