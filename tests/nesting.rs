//! Deep nesting must not freeze the window, and ordinary documents must not be affected.

use std::time::{Duration, Instant};

use mdreader::document::Document;
use mdreader::render;

const NOTICE: &str = "class=\"notice\"";
/// Generous for a debug build on a slow machine; without the limit these take minutes.
const TIME_LIMIT: Duration = Duration::from_secs(5);

fn render_in_time(name: &str, text: &str) -> String {
    render_file_in_time("test.md", name, text)
}

fn render_file_in_time(file: &str, name: &str, text: &str) -> String {
    let start = Instant::now();
    let page = render::document_page(Document::new(file, text), &|| true).html;
    let elapsed = start.elapsed();
    println!("{name}: {} bytes in {elapsed:?}", text.len());
    assert!(elapsed < TIME_LIMIT, "{name} took {elapsed:?}");
    page
}

fn nested_list(levels: usize) -> String {
    (0..levels)
        .map(|level| format!("{}- item\n", "  ".repeat(level)))
        .collect()
}

fn nested_alerts(levels: usize) -> String {
    (1..=levels)
        .map(|level| format!("{}[!NOTE]\n", "> ".repeat(level)))
        .collect()
}

#[test]
fn deep_nesting_is_shown_as_plain_text() {
    for (name, text) in [
        ("quotes 20 KB", ">".repeat(20_000)),
        ("quotes 50 KB", ">".repeat(50_000)),
        ("divs", "<div>".repeat(50_000)),
        (
            "inline tags",
            format!("a {}", "<b><i><u><s>".repeat(12_500)),
        ),
        ("nested list", nested_list(500)),
        ("nested alerts", nested_alerts(200)),
        (
            "quotes in a footnote",
            format!("[^1]: {} a", ">".repeat(20_000)),
        ),
        ("mixed containers", "> - 1. ".repeat(10_000)),
        ("tags across paragraphs", "<b>\n\n> a\n\n".repeat(10_000)),
        (
            "end tags in values",
            "<div title=\"</div>\">".repeat(10_000),
        ),
        ("end tags in comments", "<div><!--</div>-->".repeat(10_000)),
        (
            "end tags hidden by a table",
            "<div><table><tr><td></div></td></tr></table>".repeat(10_000),
        ),
        (
            "tags hidden by raw text",
            format!(
                "<div><svg><style><!--</style></svg>{}",
                "<div>".repeat(50_000)
            ),
        ),
    ] {
        let page = render_in_time(name, &text);
        assert!(page.contains(NOTICE), "{name} was not limited");
        assert!(!page.contains("<div") && !page.contains("<blockquote"));
    }
}

#[test]
fn malformed_or_wide_markup_is_read_in_linear_time() {
    for (name, text) in [
        ("tags", "<div>\n".to_owned() + &"<a ".repeat(100_000)),
        (
            "comments",
            "<div>\n".to_owned() + &"<!-- --!>".repeat(100_000),
        ),
        (
            "raw text",
            "<div>\n".to_owned() + &"<style></styl".repeat(25_000),
        ),
        ("crossed end tags", "<b><div></b>".repeat(10_000)),
        ("wide", "<div>".repeat(90) + &"<b>x</b>".repeat(20_000)),
    ] {
        let page = render_in_time(name, &text);
        assert!(!page.contains(NOTICE), "{name} was limited");
    }
}

#[test]
fn plain_text_keeps_the_whole_file_and_stays_escaped() {
    let text = format!("\n<script>x</script>\n{}canción", ">".repeat(200));
    let page = render_in_time("escaped", &text);
    assert!(page.contains(NOTICE));
    assert!(!page.contains("<script"));
    assert!(page.contains("&lt;script&gt;x"));
    assert_eq!(page.matches("&gt;").count(), 202);
    assert!(page.contains("canción</pre>"));
}

#[test]
fn ordinary_documents_are_not_limited() {
    for (name, text) in [
        ("nested list", nested_list(20)),
        ("nested quotes", format!("{} a", ">".repeat(50))),
        ("long list", "- item\n".repeat(5_000)),
        ("paragraphs without end tags", "<p>text\n".repeat(1_000)),
        (
            "table without end tags",
            format!("<table>{}</table>", "<tr><td>a<td>b\n".repeat(1_000)),
        ),
        (
            "list without end tags",
            format!("<ul>{}</ul>", "<li><p>text\n".repeat(1_000)),
        ),
        ("icons", "<svg><path d=\"M0 0\"/></svg>\n".repeat(1_000)),
        ("code", format!("```html\n{}\n```", "<div>".repeat(1_000))),
    ] {
        let page = render_in_time(name, &text);
        assert!(!page.contains(NOTICE), "{name} was limited");
    }
}

#[test]
fn common_raw_html_keeps_its_structure() {
    let page = render_in_time(
        "details",
        "<details>\n<summary>More</summary>\n\n- **item**\n\n</details>\n\nAfter < here.",
    );
    assert!(page.contains(
        "<details>\n<summary>More</summary>\n<ul>\n<li><strong>item</strong></li>\n</ul>\n\
         </details>\n<p>After &lt; here.</p>"
    ));
}

#[test]
fn new_syntax_is_read_in_linear_time() {
    let cells = "|a".repeat(100);
    let table = format!("{cells}|\n{}|\n{}", "|-".repeat(100), "|a|\n".repeat(300));
    let footnotes: String = (0..1_000)
        .map(|n| format!("a[^{n}]\n\n[^{n}]: b[^{}]\n\n", n + 1))
        .collect();
    for (name, text) in [
        ("equal headings", "# a\n".repeat(5_000)),
        ("short table rows", table),
        ("footnotes", footnotes),
        ("references", "[^1] ".repeat(5_000) + "\n\n[^1]: a"),
        (
            "front matter",
            "---\n".to_owned() + &"a: b\n".repeat(50_000),
        ),
        ("strikethrough", "~~a ".repeat(20_000)),
        ("tasks", "- [ ] a\n".repeat(10_000)),
        ("unbalanced exports", "export (\n\n".repeat(10_000)),
        (
            "late balance",
            "export (\n\n".repeat(10_000) + &")".repeat(10_000),
        ),
        ("components", "<Abc>\n\n".repeat(10_000)),
        ("raw blocks", "- <pre>\n\n  <Abc>\n\n".repeat(10_000)),
        ("open fences", "<Abc>\n~~~a\n\n".repeat(10_000)),
        ("inline components", "a <Abc> ".repeat(10_000)),
        ("open braces", "a {".repeat(50_000)),
        (
            "nested braces",
            format!("a {}b{}", "{".repeat(50_000), "}".repeat(50_000)),
        ),
        ("open braces in tags", "a <Abc b={ '".repeat(20_000)),
        ("inline expressions", "a {b}`c` ".repeat(10_000)),
        ("unclosed tags", "a <Abc b=\"".repeat(20_000)),
        ("unclosed comments", "a\n\n- <!--\n\n".repeat(10_000)),
        ("prices", "$5 **$6** ".repeat(20_000)),
        ("unclosed formulas", "$a{ ".repeat(20_000)),
        ("dollar signs", "$".repeat(100_000)),
    ] {
        for file in ["test.md", "test.mdx"] {
            let page = render_file_in_time(file, &format!("{name} in {file}"), &text);
            assert!(!page.contains(NOTICE), "{name} was limited");
        }
    }
}

#[test]
fn a_tag_in_a_table_is_not_copied_for_each_row() {
    let title = "t".repeat(20_000);
    for (open, row) in [
        ("<table>", "<tr>x"),
        ("<table><tr>", "<tr>x"),
        ("<table><tbody>", "<tbody>x"),
        ("<table><tr><td>a</td>", "<td>a</td>x"),
        ("<table>", "<col>x"),
        ("<table>", "<table>x</table>"),
        ("<table><caption>a</caption>", "<caption></caption>x"),
    ] {
        let text = format!("{open}<b title=\"{title}\">{}", row.repeat(4_000));
        let page = render::document_page(Document::new("test.md", text), &|| true).html;
        assert!(page.len() < 500_000, "{open} {row}: {} bytes", page.len());
        assert_eq!(page.matches("<b title").count(), 1, "{open}");
    }
}
