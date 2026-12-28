//! Checks that inline JSX and expressions are shown as code, with every character kept.

use mdreader::document::Document;
use mdreader::render;

fn render_mdx(text: &str) -> String {
    render::document_page(&Document {
        name: "test.mdx".to_owned(),
        text: text.to_owned(),
    })
}

#[test]
fn inline_tags_and_expressions_keep_every_character() {
    for code in [
        "<motion.div animate={{ x: 1 }}>",
        "</motion.div>",
        "<Icon size={a > b ? 1 : 2} on={() => *x*} />",
        "<A title=\"a > *b*\" {...props} />",
        "<div style={{ a: '*' }} b={x>1}>",
        "{a * b * c}",
        "{/* a *note* */}",
        "{`${a} *b*`}",
        "{a[0](b)}",
        "<>",
        "{\"``\"}",
        "{a}{b}<UI.C d={{ e: 1 }}>",
    ] {
        let shown = code.replace('<', "&lt;").replace('>', "&gt;");
        let shown = format!("<code>{shown}</code>");
        for text in [
            format!("One {code} *after*"),
            format!("- item {code} *after*"),
            format!("> [link {code}](b.md) *after*"),
            format!("| a |\n|---|\n| b {code} *after* |"),
            format!("# *b* {code} *after*"),
            format!("`x` a **{code}** \\` *after*"),
        ] {
            let page = render_mdx(&text);
            assert!(page.contains(&shown), "{text}\n{page}");
            assert!(page.contains("<em>after</em>"), "{text}\n{page}");
        }
    }
    for (text, expected) in [
        ("a\n{b *\nc*} *d*", "<code>{b * c*}</code> <em>d</em>"),
        ("a {b*c*d}`e` *f*", "<code>{b*c*d}`e`</code> <em>f</em>"),
        ("a `e`{b*c*d} *f*", "<code>`e`{b*c*d}</code> <em>f</em>"),
        ("<motion.div\n  a={{ x: 1 }}\n>\n  b", "}}\n&gt;\n  b"),
    ] {
        let page = render_mdx(text);
        assert!(page.contains(expected), "{text}\n{page}");
    }
}

#[test]
fn text_that_is_not_jsx_is_left_alone() {
    for (text, expected) in [
        ("a { *b*", "a { <em>b</em>"),
        ("\\{*b*}", "{<em>b</em>}"),
        ("1 < 2 {", "1 &lt; 2 {"),
        ("`{a}` {", "<code>{a}</code> {"),
        ("a { `}`", "a { <code>}</code>"),
        ("[a](https://b.c/{d})", "<a href=\"https://b.c/"),
        ("a <https://b.c/{d}>", ">https://b.c/{d}</a>"),
        ("[{a}]\n\n[x {a}]\n\n[x {a}]: https://b.c", ">x {a}</a>"),
        ("- a\n\n      {b}", "<pre><code>{b}"),
    ] {
        let page = render_mdx(text);
        assert!(page.contains(expected), "{text}\n{page}");
    }
    let page = render_mdx("# Version {v}\n\n![a {b}](c.png)");
    assert!(page.contains("<h1 id=\"version\">"), "{page}");
    assert!(page.contains("alt=\"a {b}\""), "{page}");
}
