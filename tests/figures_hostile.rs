//! Checks that formulas and diagrams cannot attack the page or hold it up.

use std::time::{Duration, Instant};

use mdreader::document::Document;
use mdreader::{drawing, render};

struct Rendered {
    html: String,
    diagrams: Vec<String>,
}

fn render_text(text: &str) -> Rendered {
    drawing::set_program(env!("CARGO_BIN_EXE_mdreader"));
    let page = render::document_page(Document::new("test.md", text));
    let (_, html) = page.html.split_once("<main>").expect("page has a main");
    Rendered {
        html: html.to_owned(),
        diagrams: page.diagrams,
    }
}

fn fenced(kind: &str, source: &str) -> String {
    format!("```{kind}\n{source}\n```\n")
}

#[test]
fn a_diagram_cannot_bring_active_content() {
    let hostile = [
        "flowchart LR\nA-->B\nstyle A fill:url(https://evil.example/a)",
        "flowchart LR\nA-->B\nstyle A fill:\"/><script>alert(1)</script><rect a=\"",
        "flowchart LR\nA-->B\nclassDef x fill:\"/><image href=\"https://evil.example/\"/>\nclass A x",
        "flowchart LR\nA[<img src=x onerror=alert(1)>]-->B[\"<script>alert(1)</script>\"]",
        "flowchart LR\nA-->B\nclick A \"javascript:alert(1)\"\nclick B href \"https://evil.example/\"",
        "%%{init: {\"themeCSS\": \"*{background:url(https://evil.example/)}\"}}%%\nflowchart LR\nA-->B",
        "%%{init: {\"theme\": \"dark\", \"themeVariables\": {\"primaryColor\": \"url(//evil)\"}}}%%\n\
         flowchart LR\nA-->B",
    ];
    for source in hostile {
        let page = render_text(&fenced("mermaid", source));
        for svg in &page.diagrams {
            let svg = svg.to_lowercase();
            for forbidden in [
                "<script", "<image", "<img", "<a ", "<style", "href", "url(h", "url(/",
            ] {
                assert!(!svg.contains(forbidden), "{forbidden}\n{source}\n{svg}");
            }
        }
        for forbidden in ["<script", "<img src", "onerror=alert(1)>"] {
            assert!(!page.html.contains(forbidden), "{source}\n{}", page.html);
        }
    }
    // Links and themes are only ignored; the diagram itself is fine.
    for source in &hostile[4..] {
        assert_eq!(
            render_text(&fenced("mermaid", source)).diagrams.len(),
            1,
            "{source}"
        );
    }
}

#[test]
fn a_formula_cannot_bring_active_content() {
    for source in [
        "\\operatorname{<script>alert(1)</script>}",
        "\\operatorname{<img src=x onerror=alert(1)>}",
        "\\operatorname{</math><a href=\"https://evil.example/\">x</a>}",
        "\\text{<script>alert(1)</script>}",
        "\\href{javascript:alert(1)}{x}",
    ] {
        let page = render_text(&fenced("math", source)).html;
        for forbidden in ["<script", "<img", "<a ", "<p id"] {
            assert!(!page.contains(forbidden), "{source}\n{page}");
        }
    }
}

#[test]
fn a_document_cannot_write_figures_itself() {
    let page = render_text(
        "<math><mi>x</mi></math> <img class=\"diagram\" src=\"/diagram?n=0\"> $x$ mdreader-0-0;",
    );
    assert_eq!(page.html.matches("<math").count(), 1, "{}", page.html);
    assert!(!page.html.contains("/diagram?n="), "{}", page.html);
    assert!(page.html.contains("mdreader-0-0;"), "{}", page.html);
}

#[test]
fn hostile_figures_do_not_block_the_page() {
    // A page may take 5 seconds; the rest is for starting processes on a slow machine.
    const TIME_LIMIT: Duration = Duration::from_secs(9);
    let crossed: String = (0..60)
        .map(|n| format!("n{n}"))
        .collect::<Vec<_>>()
        .join(" & ");
    let nested = |open: &str, count: usize, close: &str| {
        format!("{}x{}", open.repeat(count), close.repeat(count))
    };
    for (name, kind, source) in [
        (
            "memory",
            "mermaid",
            "block-beta\ncolumns 999999999\na b".to_owned(),
        ),
        (
            "stack",
            "mermaid",
            format!(
                "%%{{init: {{\"a\": {}}}}}%%\nflowchart LR\nA-->B",
                nested("[", 20_000, "]")
            ),
        ),
        (
            "time",
            "mermaid",
            format!("flowchart LR\n{crossed} --> {crossed}"),
        ),
        (
            "size",
            "mermaid",
            format!("flowchart LR\nA[{}]", "a".repeat(60_000)),
        ),
        ("braces", "math", nested("{", 4_500, "}")),
        ("roots", "math", "\\sqrt".repeat(1_900) + "x"),
        ("fractions", "math", nested("\\frac{", 900, "}{x}")),
        ("fences", "math", "\\left(".repeat(1_600)),
        ("macro", "math", "\\def\\a{\\a\\a}\\a".to_owned()),
        ("long", "math", "x+".repeat(20_000)),
    ] {
        let start = Instant::now();
        let good = "\nAfter $x$.\n";
        let page = render_text(&(fenced(kind, &source) + good));
        let elapsed = start.elapsed();
        println!("{name}: {elapsed:?}");
        assert!(elapsed < TIME_LIMIT, "{name} took {elapsed:?}");
        assert!(page.html.contains("<pre><code>"), "{name} was drawn");
        // The next figure gets a new process.
        assert!(
            page.html.contains("After <math "),
            "{name} broke the others"
        );
    }
}

#[test]
fn many_figures_stay_within_the_limits() {
    let start = Instant::now();
    let page = render_text(&"$x$ ".repeat(6_000));
    assert_eq!(page.html.matches("<math ").count(), 5_000);
    assert_eq!(page.html.matches("<code>$x$</code>").count(), 1_000);

    let page = render_text(&"$$a ".repeat(20_000));
    assert_eq!(page.html.matches("<math ").count(), 5_000);

    let page = render_text(&fenced("mermaid", "pie\n\"a\" : 1").repeat(110));
    assert_eq!(page.diagrams.len(), 100);
    assert_eq!(page.html.matches("<pre><code>pie\n").count(), 10);
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
}
