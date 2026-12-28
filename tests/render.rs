//! Checks that ordinary Markdown comes out as the expected HTML.

use std::path::Path;

use mdreader::render;

#[test]
fn basic_markdown_is_formatted() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/basic.md");
    let page = render::page_for(Some(&path));
    for expected in [
        "<title>basic.md</title>",
        "<h1>Basic document</h1>",
        "<p>A paragraph with <em>emphasis</em>, <strong>strong</strong>, <code>code</code> \
         and accents: canción, ñ.</p>",
        "<ul>\n<li>first item</li>\n<li>second item</li>\n</ul>",
        "<blockquote>\n<p>A quote.</p>\n</blockquote>",
        "&lt;b&gt;not bold&lt;/b&gt;",
    ] {
        assert!(page.contains(expected), "missing: {expected}\n{page}");
    }
}
