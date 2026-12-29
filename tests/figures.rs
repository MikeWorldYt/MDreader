//! Checks formulas and diagrams: drawn when possible, and shown as code otherwise.

use std::path::Path;

use mdreader::document::Document;
use mdreader::view::protocol::{Diagrams, diagram, respond};
use mdreader::{drawing, render};
use wry::http::Uri;

struct Rendered {
    html: String,
    diagrams: Vec<String>,
}

fn render_file(name: &str, text: &str) -> Rendered {
    drawing::set_program(env!("CARGO_BIN_EXE_mdreader"));
    let page = render::document_page(Document::new(name, text), &|| true);
    let (_, html) = page.html.split_once("<main>").expect("page has a main");
    Rendered {
        html: html.to_owned(),
        diagrams: page.diagrams,
    }
}

fn render_text(text: &str) -> Rendered {
    render_file("test.md", text)
}

fn sample() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.md");
    std::fs::read_to_string(path)
        .expect("fixture is readable")
        .replace("\r\n", "\n")
}

#[test]
fn formulas_become_mathml() {
    let page = render_text("Area $\\pi r^2$ and $$x$$\n\n```math\n\\frac{a}{b}\n```\n");
    for expected in [
        "<p>Area <math display=\"inline\"><mi>π</mi><msup><mi>r</mi><mn>2</mn></msup></math> and",
        "<math display=\"block\"><mi>x</mi></math></p>",
        "<p><math display=\"block\"><mfrac><mrow><mi>a</mi></mrow><mrow><mi>b</mi></mrow></mfrac></math></p>",
    ] {
        assert!(page.html.contains(expected), "{expected}\n{}", page.html);
    }
    assert!(!page.html.contains("<code"), "{}", page.html);
}

#[test]
fn functions_keep_their_index() {
    let page = render_text("$2\\sin^2 x$ $2\\frac\\sin\\cos$\n");
    let expected = "<mn>2</mn><mspace width=\"0.1667em\"></mspace>\
                    <msup><mi>sin</mi><mn>2</mn></msup>";
    assert!(page.html.contains(expected), "{}", page.html);
    // Without braces the library writes a fraction of more than two parts.
    assert!(page.html.contains("<code>$2\\frac\\sin\\cos$</code>"));
}

#[test]
fn formulas_work_inside_other_content() {
    let page = render_text(
        "# Growth of $x_1$\n\n- $a$\n\n| $b$ | $5 |\n|---|---|\n| **$c$** | $6 |\n\n\
         [link $d$](https://a.b) ![image $e$](a.png)\n",
    );
    assert_eq!(page.html.matches("<math").count(), 5, "{}", page.html);
    for expected in [
        "<h1 id=\"growth-of-x_1\">",
        "$5</th>",
        "$6</td>",
        "alt=\"image $e$\"",
    ] {
        assert!(page.html.contains(expected), "{expected}\n{}", page.html);
    }
}

#[test]
fn prices_stay_text_and_keep_their_formatting() {
    let page = render_text("From **$5**/**$10** to US$20, \\$30 or $40-$50. `$x$` ＄ ﹩");
    let expected = "<p>From <strong>$5</strong>/<strong>$10</strong> to US$20, $30 or $40-$50. \
                    <code>$x$</code> ＄ ﹩</p>";
    assert!(page.html.contains(expected), "{}", page.html);

    let page = render_text("---\nprice: \u{fe69}5\n---\n$5\n");
    assert!(page.html.contains("price: \u{fe69}5"), "{}", page.html);
}

#[test]
fn unsupported_formulas_show_their_source() {
    let page = render_text("a $\\nope{x}$ $$\\frac{a}$$\n\n```math\n\\nope <b>\n```\n");
    for expected in [
        "<code>$\\nope{x}$</code>",
        "<code>$$\\frac{a}$$</code>",
        "<pre><code>\\nope &lt;b&gt;\n</code></pre>",
    ] {
        assert!(page.html.contains(expected), "{expected}\n{}", page.html);
    }
    assert!(!page.html.contains("<math"));
}

#[test]
fn braces_in_a_formula_are_not_jsx() {
    let text = "Sum $\\frac{a}{b}$ of {props.x} costs $5 or {`$${y}`}.\n\n\
                $$\n\\sqrt{x}\n$$\n\n<Box a={1} />\n\n```math\n{x}\n```\n";
    let page = render_file("test.mdx", text);
    assert_eq!(page.html.matches("<math").count(), 3, "{}", page.html);
    for expected in [
        "<mfrac><mrow><mi>a</mi></mrow><mrow><mi>b</mi></mrow></mfrac>",
        "<code>{props.x}</code>",
        "costs $5 or",
        "{`$${y}`}</code>",
        "&lt;Box a={1} /&gt;",
    ] {
        assert!(page.html.contains(expected), "{expected}\n{}", page.html);
    }
}

#[test]
fn common_diagrams_become_images() {
    let page = render_text(&sample());
    assert_eq!(page.diagrams.len(), 7, "{}", page.html);
    for index in 0..7 {
        let image = format!("<p><img class=\"diagram\" src=\"/diagram?n={index}\" width=\"");
        assert!(page.html.contains(&image), "{image}\n{}", page.html);
    }
    assert!(page.html.contains("alt=\"pie&#32;title"), "{}", page.html);
    for (index, label) in [
        "Copy new files",
        "robocopy",
        "Mirror",
        "Copying",
        "PROJECT",
        "Restore test",
        "Documents",
    ]
    .iter()
    .enumerate()
    {
        assert!(page.diagrams[index].contains(label), "{label}");
    }
    // The two examples that are not supported.
    assert!(page.html.contains("<code>$\\unknowncommand{x}$</code>"));
    assert!(page.html.contains("<pre><code>notADiagram\n"));
}

#[test]
fn diagrams_that_would_lose_text_stay_code() {
    let page = render_text("```mermaid\nkanban\n  Todo\n    [Task A]\n```\n");
    assert!(page.diagrams.is_empty() && page.html.contains("<pre><code>kanban\n"));
}

#[test]
fn diagrams_are_served_with_the_security_headers() {
    drawing::set_program(env!("CARGO_BIN_EXE_mdreader"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.md");
    let page = respond(
        &Uri::from_static("mdreader://localhost/"),
        Some(&path),
        &|| true,
    );
    let diagrams = page
        .extensions()
        .get::<Diagrams>()
        .expect("page carries its diagrams");
    for (address, status) in [
        ("mdreader://localhost/diagram?n=0", 200),
        ("mdreader://localhost/diagram?n=6", 200),
        ("mdreader://localhost/diagram?n=7", 404),
        ("mdreader://localhost/diagram?n=-1", 404),
        ("mdreader://localhost/diagram", 404),
    ] {
        let response = diagram(&Uri::from_static(address), diagrams).expect("a diagram address");
        assert_eq!(response.status(), status, "{address}");
        let headers = response.headers();
        let policy = headers["content-security-policy"]
            .to_str()
            .unwrap_or_default();
        assert!(policy.starts_with("default-src 'none';"), "{address}");
        assert_eq!(headers["x-content-type-options"], "nosniff", "{address}");
        if status == 200 {
            assert_eq!(headers["content-type"], "image/svg+xml", "{address}");
            assert!(response.body().starts_with(b"<svg"), "{address}");
        }
    }
    for address in [
        "mdreader://localhost/",
        "mdreader://evil.example/diagram?n=0",
    ] {
        assert!(diagram(&Uri::from_static(address), diagrams).is_none());
    }
}
