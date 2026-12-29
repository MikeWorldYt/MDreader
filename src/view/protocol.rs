//! Answers every request the page makes. Nothing is fetched from the network.

use std::borrow::Cow;
use std::path::Path;

use wry::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, HeaderValue, X_CONTENT_TYPE_OPTIONS,
    X_DNS_PREFETCH_CONTROL,
};
use wry::http::{Response, StatusCode, Uri};

use crate::render;

pub const SCHEME: &str = "mdreader";

const HOST: &str = "localhost";
const STYLESHEET: &[u8] = include_bytes!("../../assets/style.css");
const POLICY: &str = "default-src 'none'; img-src 'self'; style-src 'self'; \
    style-src-attr 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// `wry` maps `http://mdreader.<host>/` to `mdreader://<host>/`, for any host.
pub fn respond(uri: &Uri, current: Option<&Path>) -> Response<Cow<'static, [u8]>> {
    if uri.host() != Some(HOST) {
        return not_found();
    }
    match uri.path() {
        // Images such as `/?1`, `/?2` would otherwise render the document again each time.
        "/" if uri.query().is_none() => {
            let page = render::page_for(current).into_bytes();
            response(StatusCode::OK, "text/html; charset=utf-8", page.into())
        }
        "/style.css" => response(StatusCode::OK, "text/css; charset=utf-8", STYLESHEET.into()),
        _ => not_found(),
    }
}

fn not_found() -> Response<Cow<'static, [u8]>> {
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
