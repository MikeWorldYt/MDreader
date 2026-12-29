//! Answers every request the page makes. Nothing is fetched from the network.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use wry::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderValue, X_CONTENT_TYPE_OPTIONS,
    X_DNS_PREFETCH_CONTROL,
};
use wry::http::{Response, StatusCode, Uri};

use crate::content::Content;
use crate::document::local_path::{Folder, Kind, MAX_IMAGE_SIZE, image_type};
use crate::document::read;
use crate::drawing::IsWanted;
use crate::{local_url, render};

pub const SCHEME: &str = "mdreader";

const HOST: &str = "localhost";
const STYLESHEET: &[u8] = include_bytes!("../../assets/style.css");
const POLICY: &str = "default-src 'none'; img-src 'self'; style-src 'self'; \
    style-src-attr 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// The editor shows only text, so its page has no images and no styles of its own.
const EDITOR_POLICY: &str = "default-src 'none'; style-src 'self'; base-uri 'none'; \
    form-action 'none'; frame-ancestors 'none'";

/// Marks the response with a page that may open the file picker.
#[derive(Clone, Copy)]
pub struct Screen;

/// Goes with a response that is a page: the diagrams the page is going to ask for.
#[derive(Clone, Default)]
pub struct Diagrams(Arc<[String]>);

/// Images such as `/?1`, `/?2` do not count, or each would render the document again.
pub fn is_page(uri: &Uri, current: &Content) -> bool {
    let address = uri.path_and_query().map(|address| address.as_str());
    uri.host() == Some(HOST) && address == Some(current.address().as_str())
}

/// Gives up when `is_wanted` turns false, because nobody will see the answer then.
/// `wry` maps `http://mdreader.<host>/` to `mdreader://<host>/`, for any host.
pub fn respond(uri: &Uri, current: &Content, is_wanted: IsWanted) -> Response<Cow<'static, [u8]>> {
    if uri.host() != Some(HOST) {
        return not_found();
    }
    if is_page(uri, current) {
        return page(current, is_wanted);
    }
    match uri.path() {
        "/style.css" => response(StatusCode::OK, "text/css; charset=utf-8", STYLESHEET.into()),
        local_url::IMAGE => current
            .path()
            .and_then(|document| image(document, uri.query()))
            .unwrap_or_else(not_found),
        _ => not_found(),
    }
}

fn page(current: &Content, is_wanted: IsWanted) -> Response<Cow<'static, [u8]>> {
    let page = match current {
        Content::Editor(document, _) => {
            let html = render::editor(document).html.into_bytes();
            let mut response = response(StatusCode::OK, "text/html; charset=utf-8", html.into());
            let policy = HeaderValue::from_static(EDITOR_POLICY);
            response
                .headers_mut()
                .insert(CONTENT_SECURITY_POLICY, policy);
            return response;
        }
        Content::Unsaved(document) => Some(render::document_page(document.clone(), is_wanted)),
        Content::Nothing | Content::File(_) => render::page_for(current.path(), is_wanted),
    };
    let Some(page) = page else {
        return not_found();
    };
    let html = page.html.into_bytes();
    let mut response = response(StatusCode::OK, "text/html; charset=utf-8", html.into());
    if page.is_screen {
        response.extensions_mut().insert(Screen);
    }
    let diagrams = Diagrams(page.diagrams.into());
    response.extensions_mut().insert(diagrams);
    response
}

/// `None` when the address is not one of a diagram.
pub fn diagram(uri: &Uri, diagrams: &Diagrams) -> Option<Response<Cow<'static, [u8]>>> {
    if uri.host() != Some(HOST) || uri.path() != local_url::DIAGRAM {
        return None;
    }
    let svg = local_url::read_diagram(uri.query()).and_then(|index| diagrams.0.get(index));
    Some(svg.map_or_else(not_found, |svg| {
        let body = svg.clone().into_bytes();
        response(StatusCode::OK, "image/svg+xml", body.into())
    }))
}

/// Checks the path again, because the request may not come from a link that `render` wrote.
fn image(document: &Path, query: Option<&str>) -> Option<Response<Cow<'static, [u8]>>> {
    let path = Folder::of(document)?.find(&local_url::read(query)?, Kind::Image)?;
    let content_type = image_type(&path)?;
    let bytes = read(&path, MAX_IMAGE_SIZE).ok()?;
    Some(response(StatusCode::OK, content_type, bytes.into()))
}

pub fn not_found() -> Response<Cow<'static, [u8]>> {
    let body = b"Not found".as_slice();
    response(
        StatusCode::NOT_FOUND,
        "text/plain; charset=utf-8",
        body.into(),
    )
}

fn response(
    status: StatusCode,
    content_type: &'static str,
    body: Cow<'static, [u8]>,
) -> Response<Cow<'static, [u8]>> {
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(CONTENT_SECURITY_POLICY, HeaderValue::from_static(POLICY));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(X_DNS_PREFETCH_CONTROL, HeaderValue::from_static("off"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}
