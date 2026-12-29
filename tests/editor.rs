//! The page with the text box: hostile text stays text, and nothing leaves it unasked.

use mdreader::content::Content;
use mdreader::document::Document;
use mdreader::render;
use mdreader::view::navigation::{Decision, Shown, decide};
use mdreader::view::protocol::respond;
use wry::http::Uri;

fn editor(text: &str) -> Content {
    Content::Editor(Document::new("C:/docs/a.md", text), 3)
}

fn page(address: &str, content: &Content) -> (u16, String, String) {
    let uri = address.parse::<Uri>().expect("valid address");
    let response = respond(&uri, content, &|| true);
    let policy = response.headers()["content-security-policy"].to_str();
    (
        response.status().as_u16(),
        policy.expect("policy is text").to_owned(),
        String::from_utf8_lossy(response.body()).into_owned(),
    )
}

/// What an HTML parser reads in the text box: it drops one line break and stops at the end tag.
fn text_in_box(page: &str) -> String {
    let start = page.find("<textarea").expect("page has a text box");
    let text = &page[start..];
    let text = &text[text.find('>').expect("tag ends") + 1..];
    let text = &text[..text.find("</textarea").expect("text box ends")];
    let text = text.strip_prefix('\n').unwrap_or(text);
    let text = text.replace("&lt;", "<").replace("&gt;", ">");
    text.replace("&quot;", "\"").replace("&amp;", "&")
}

#[test]
fn text_reaches_the_box_unchanged() {
    for text in [
        "",
        "\n\nstarts and ends with empty lines\n\n",
        "</textarea><script>alert(1)</script>",
        "</TEXTAREA ><img src=x onerror=alert(1)>",
        "<!-- a --> <![CDATA[ b ]]> <?c?>",
        "&amp; &lt; &#60;/textarea&#62; &amp;lt; & &",
        "\"quotes\" 'too' `code` ${x} {y}",
        "\ttabs, trailing spaces  \n\u{feff}\u{200b}\u{2028}\u{1}é😀\u{fffd}",
    ] {
        let page = render::editor(&Document::new("a.md", text)).html;
        assert_eq!(text_in_box(&page), text, "{page}");
        assert_eq!(page.to_lowercase().matches("</textarea").count(), 1);
        for tag in ["<script", "<img", "<!--", "<?"] {
            assert!(!page.contains(tag), "{tag} in {page}");
        }
    }
}

#[test]
fn the_name_of_the_file_is_escaped() {
    let name = "</title><script>x&.md";
    let page = render::editor(&Document::new(name, "")).html;
    assert!(!page.contains("<script") && page.contains("&lt;script&gt;"));
}

#[test]
fn the_box_is_locked_until_the_program_reads_it() {
    assert!(
        render::editor(&Document::new("a.md", "a"))
            .html
            .contains("<textarea readonly ")
    );
}

#[test]
fn the_editor_has_a_stricter_policy_of_its_own() {
    let (status, policy, body) = page("mdreader://localhost/edit?n=3", &editor("text"));
    assert_eq!(status, 200);
    assert!(body.contains("text</textarea>"));
    assert_eq!(
        policy,
        "default-src 'none'; style-src 'self'; base-uri 'none'; form-action 'none'; \
         frame-ancestors 'none'"
    );
}

#[test]
fn only_the_current_page_is_answered() {
    let unsaved = Content::Unsaved(Document::new("C:/docs/a.md", "# New *text*"));
    for (address, content, expected) in [
        ("/edit?n=3", &editor("a"), 200),
        ("/edit?n=2", &editor("a"), 404),
        ("/edit", &editor("a"), 404),
        ("/", &editor("a"), 404),
        ("/", &unsaved, 200),
        ("/edit?n=3", &unsaved, 404),
        ("/view", &unsaved, 404),
        ("/edit?n=3", &Content::Nothing, 404),
    ] {
        let (status, ..) = page(&format!("mdreader://localhost{address}"), content);
        assert_eq!(status, expected, "{address}");
    }
    let (_, _, body) = page("mdreader://localhost/", &unsaved);
    assert!(body.contains("New <em>text</em></h1>"), "{body}");
}

#[test]
fn documents_that_can_be_edited_have_a_link_to_the_editor() {
    let link = "href=\"/edit\"";
    let html = |text: &str| render::document_page(Document::new("a.md", text), &|| true).html;
    assert!(html("text").contains(link));
    assert!(html("").contains(link));
    assert!(!html(&"a ".repeat(1024 * 1024 + 1)).contains(link));
    // A document cannot write one that looks the same.
    let imitation = html("<a class=\"mode\" href=\"/edit\">Edit</a>");
    assert_eq!(imitation.matches("class=\"mode\"").count(), 1);
    assert_eq!(imitation.matches(link).count(), 1);
}

#[test]
fn nothing_leaves_the_editor_or_unsaved_text_without_the_program() {
    for (path, shown, expected) in [
        ("/view", Shown::Editor, Decision::ToggleEditor),
        ("/edit?n=3", Shown::Editor, Decision::Reload),
        ("/", Shown::Editor, Decision::Deny),
        ("/edit", Shown::Editor, Decision::Deny),
        ("/#a", Shown::Editor, Decision::Deny),
        ("/note?p=a.md", Shown::Editor, Decision::Deny),
        ("/open", Shown::Editor, Decision::Deny),
        ("/", Shown::Unsaved, Decision::Reload),
        ("/#a", Shown::Unsaved, Decision::Allow),
        ("/edit", Shown::Unsaved, Decision::ToggleEditor),
        ("/edit?n=3", Shown::Unsaved, Decision::Deny),
        ("/open", Shown::Unsaved, Decision::Deny),
        ("/edit", Shown::Document, Decision::ToggleEditor),
        ("/edit?n=3", Shown::Document, Decision::Deny),
        ("/view", Shown::Document, Decision::Deny),
        ("/edit", Shown::Screen, Decision::Deny),
    ] {
        let url = format!("http://mdreader.localhost{path}");
        assert_eq!(decide(&url, shown), expected, "{path} {shown:?}");
    }
    for url in ["https://example.com/", "file:///C:/b.md", "javascript:x"] {
        assert_eq!(decide(url, Shown::Editor), Decision::Deny, "{url}");
    }
}
