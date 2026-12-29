//! Checks which local files a document can reach, from the text of a path to the response.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use std::{env, fs, process};

use mdreader::content::Content;
use mdreader::document::Document;
use mdreader::document::local_path::{Folder, Kind, is_allowed};
use mdreader::render;
use mdreader::view::protocol::respond;
use wry::http::{StatusCode, Uri};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn temporary_folder(name: &str) -> PathBuf {
    let root = env::temp_dir().join(format!("mdreader-{name}-{}", process::id()));
    fs::create_dir_all(&root).expect("temporary folder");
    root
}

fn get(address: &str) -> (StatusCode, String, usize) {
    let uri = address.parse::<Uri>().expect("valid address");
    let response = respond(&uri, &Content::File(fixture("links.md")), &|| true);
    let content_type = &response.headers()["content-type"];
    (
        response.status(),
        content_type.to_str().unwrap_or_default().to_owned(),
        response.body().len(),
    )
}

#[test]
fn only_plain_relative_paths_are_allowed() {
    for path in [
        "a.EXT",
        "./a.EXT",
        "../../a b/ñ.EXT",
        r"sub\a.EXT",
        "console.EXT",
        "com10.EXT",
        ".hidden/a.EXT",
    ] {
        assert!(is_allowed(&path.replace("EXT", "png"), Kind::Image));
        assert!(is_allowed(&path.replace("EXT", "MDX"), Kind::Note));
    }
    for path in [
        "/a.EXT",
        r"\a.EXT",
        "//server/share/a.EXT",
        r"\\server\share\a.EXT",
        r"/\server/share/a.EXT",
        r"\\?\C:\a.EXT",
        r"\\.\pipe\a.EXT",
        "//./pipe/a.EXT",
        r"\??\C:\a.EXT",
        r"C:\a.EXT",
        "C:a.EXT",
        "file:a.EXT",
        "file:///C:/a.EXT",
        "a.txt:b.EXT",
        "sub/C:/a.EXT",
        "nul.EXT",
        "sub/CON.EXT",
        "aux .EXT",
        "com1.EXT",
        "LPT².x.EXT",
        "conin$/a.EXT",
        "sub./a.EXT",
        "sub /a.EXT",
        "a\0.EXT",
        "a\n.EXT",
        "a.EXT ",
        "a.EXT.",
        "a.EXT/..",
        "EXT",
        ".EXT",
        "a.exe",
        "",
    ] {
        for (extension, kind) in [("png", Kind::Image), ("md", Kind::Note)] {
            let path = path.replace("EXT", extension);
            assert!(!is_allowed(&path, kind), "{path:?}");
        }
    }
    assert!(!is_allowed("a.md", Kind::Image) && !is_allowed("a.png", Kind::Note));
    assert!(!is_allowed(
        &format!("{}.png", "a".repeat(2_000)),
        Kind::Image
    ));
}

#[test]
fn only_ordinary_files_are_found() {
    let folder = Folder::of(&fixture("links.md")).expect("fixtures exist");
    let note = folder.find("images/../notes/second note.md", Kind::Note);
    assert!(note.is_some_and(|path| {
        path.is_absolute()
            && path.ends_with("notes/second note.md")
            && !path.to_string_lossy().starts_with(r"\\?\")
    }));
    assert_eq!(folder.find("notes/missing.md", Kind::Note), None);

    let root = temporary_folder("links");
    fs::create_dir_all(root.join("docs/folder.png")).expect("temporary folder");
    fs::create_dir_all(root.join("other")).expect("temporary folder");
    fs::write(root.join("other/a.png"), "x").expect("temporary file");
    let junction = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([root.join("docs").join("link"), root.join("other")])
        .output()
        .expect("mklink runs");
    let folder = Folder::of(&root.join("docs/a.md")).expect("folder exists");
    let found = ["../other/a.png", "folder.png", "link/a.png"]
        .map(|path| folder.find(path, Kind::Image).is_some());
    let reached = root.join("docs/link/a.png").exists();
    fs::remove_dir_all(&root).expect("temporary folder is removed");

    assert!(junction.status.success() && reached);
    assert_eq!(found, [true, false, false]);
}

#[test]
fn images_are_served_only_from_checked_paths() {
    for (path, content_type) in [
        ("images/photo.png", "image/png"),
        ("images%2Fa%C3%B1o%20nuevo.jpg", "image/jpeg"),
        ("images/diagram.svg", "image/svg+xml"),
        ("notes/../images/wide.webp", "image/webp"),
    ] {
        let (status, found_type, length) = get(&format!("mdreader://localhost/img?p={path}"));
        assert_eq!(
            (status, found_type.as_str()),
            (StatusCode::OK, content_type)
        );
        assert!(length > 100);
    }
    for query in [
        "",
        "?",
        "?p=",
        "?q=images/photo.png",
        "?p=images/missing.png",
        "?p=basic.md",
        "?p=C:/Windows/Web/Wallpaper/Windows/img0.jpg",
        "?p=%2F%2Fserver/share/a.png",
        "?p=%5C%5C.%5Cpipe%5Ca.png",
        "?p=images/photo.png:stream.png",
        "?p=images/photo.png%00.png",
        "?p=%FF.png",
        "?p=images%252Fphoto.png",
    ] {
        let (status, ..) = get(&format!("mdreader://localhost/img{query}"));
        assert_eq!(status, StatusCode::NOT_FOUND, "{query}");
    }
}

#[test]
fn links_and_images_get_the_right_address() {
    let page = render::page_for(Some(&fixture("links.md")), &|| true)
        .expect("page is wanted")
        .html;
    for expected in [
        "href=\"/note?p=notes/second%20note.md\"",
        "href=\"/note?p=notes%5Csecond%20note.md\"",
        "<a href=\"/note?p=sample.mdx\" title=\"sample.mdx\" rel=\"noopener noreferrer\">Raw HTML link</a>",
        "href=\"/note?p=notes/missing.md\"",
        "href=\"https://example.com/a?b=c\" title=\"https://example.com/a?b=c\"",
        "href=\"https://example.com/\" title=\"https://example.com/\nExample site\"",
        "href=\"mailto:someone@example.com\" title=\"mailto:someone@example.com\"",
        "<a rel=\"noopener noreferrer\" title=\"report.pdf\">a document</a>",
        "href=\"#images\"",
        "<img src=\"/img?p=images/photo.png\" alt=\"Blue rectangle with a white circle\">",
        "src=\"/img?p=images/a%C3%B1o%20nuevo.jpg\"",
        "src=\"/img?p=images/wide.webp\"",
        "<img src=\"/img?p=images/photo.png\" width=\"120\" alt=\"Small copy\">",
        "<img alt=\"A missing picture\">",
        "<img alt=\"A remote picture\">",
        "<img alt=\"A text file\">",
        "description: <img alt=\"images/missing.png\">",
        "<img alt=\"A raw remote picture\">",
    ] {
        assert!(page.contains(expected), "missing: {expected}\n{page}");
    }
    assert_eq!(page.matches("href=\"/note?").count(), 5);
    assert_eq!(page.matches(" src=").count(), 5);
}

#[test]
fn every_spelling_of_an_image_gets_one_address() {
    let text = "![](images/photo.png) ![](IMAGES/Photo.PNG) ![](images%5Cphoto.png)
        ![](notes/../images/./photo.png) ![](../fixtures/images/photo.png)";
    let page = render::document_page(Document::new(fixture("test.md"), text), &|| true).html;
    let count = page.matches("src=\"/img?p=images/photo.png\"").count();
    assert_eq!(count, 5, "{page}");
}

#[test]
fn large_images_are_limited_one_by_one_and_together() {
    const LIMIT: u64 = 50 * 1024 * 1024;
    let root = temporary_folder("sizes");
    let create = |name: &str, size| {
        let file = fs::File::create(root.join(name)).expect("temporary file");
        file.set_len(size).expect("temporary file has room");
    };
    create("0.png", LIMIT);
    create("over.png", LIMIT + 1);
    for n in 1..12 {
        fs::hard_link(root.join("0.png"), root.join(format!("{n}.png"))).expect("same drive");
    }
    let path = root.join("a.md");
    let status = |name: &str| {
        let uri = format!("mdreader://localhost/img?p={name}").parse::<Uri>();
        respond(
            &uri.expect("valid address"),
            &Content::File(path.clone()),
            &|| true,
        )
        .status()
    };
    let served = ["0.png", "over.png"].map(status);
    let mut text = "![](over.png)\n".to_owned();
    text.extend((0..12).map(|n| format!("![]({n}.png) ![](./{n}.PNG)\n")));
    let page = render::document_page(Document::new(&path, text), &|| true).html;
    fs::remove_dir_all(&root).expect("temporary folder is removed");

    assert_eq!(served, [StatusCode::OK, StatusCode::NOT_FOUND]);
    assert!(!page.contains("p=over.png") && page.contains("p=9.png"));
    assert_eq!(page.matches(" src=").count(), 20, "{page}");
}

#[test]
fn an_embedded_image_is_not_its_own_description() {
    let text = format!("![](data:image/png;base64,{})", "A".repeat(10_000));
    let page = render::document_page(Document::new("test.md", text), &|| true).html;
    assert!(page.contains("<p><img alt=\"Image\"></p>"), "{page}");
}

#[test]
fn many_images_do_not_slow_the_page_down() {
    let path = fixture("test.md");
    let same = "![](images/photo.png)\n".repeat(20_000);
    let missing: String = (0..20_000).map(|n| format!("![]({n}.png)\n")).collect();
    let detour = "images/../".repeat(90);
    let winding: String = (0..2_000)
        .map(|n| format!("![]({detour}{n}.png)\n"))
        .collect();
    let deep = "x/".repeat(31);
    let deep: String = (0..20_000)
        .map(|n| format!("![]({deep}{n}.png)\n"))
        .collect();
    for (text, count) in [
        (same, 20_000),
        (missing, 20_000),
        (winding, 2_000),
        (deep, 20_000),
    ] {
        let start = Instant::now();
        let page = render::document_page(Document::new(&path, text), &|| true).html;
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
        assert_eq!(page.matches("<img").count(), count);
    }
}
