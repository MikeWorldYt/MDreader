//! Builds the native window and the locked-down webview inside it.

mod keys;
pub mod navigation;
pub mod protocol;
mod server;

use std::cell::Cell;
use std::env;
use std::error::Error;
use std::path::PathBuf;
use std::rc::Rc;

use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoop, EventLoopProxy};
use tao::window::{Theme, Window, WindowBuilder};
use wry::{NewWindowResponse, PageLoadEvent, RGBA, WebContext, WebView, WebViewBuilder};

use crate::app::{AppEvent, CurrentFile};
use navigation::{Decision, Shown};
use server::Server;

const PAGE_URL: &str = "http://mdreader.localhost/";

pub struct View {
    // Declared before the window: fields drop in order, and the webview lives inside it.
    webview: WebView,
    window: Window,
    /// From the choice of a new file until its page replaces the old one.
    is_leaving: Rc<Cell<bool>>,
}

impl View {
    pub fn new(
        event_loop: &EventLoop<AppEvent>,
        title: &str,
        current: &CurrentFile,
    ) -> Result<Self, Box<dyn Error>> {
        // Hidden until the first page is ready, to avoid a white flash in dark mode.
        let window = WindowBuilder::new()
            .with_title(title)
            .with_inner_size(LogicalSize::new(900.0, 800.0))
            .with_visible(false)
            .build(event_loop)?;
        let is_leaving = Rc::default();
        let proxy = event_loop.create_proxy();
        let webview = build_webview(&window, &proxy, current, &is_leaving)?;
        keys::attach(&webview, proxy)?;
        Ok(Self {
            webview,
            window,
            is_leaving,
        })
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }

    pub fn show(&self) {
        if !self.is_visible() {
            self.window.set_visible(true);
            self.window.set_focus();
            // Without this the page ignores scroll keys until it is clicked.
            let _ = self.webview.focus();
        }
    }

    /// Navigates instead of reloading, so a new file does not inherit the scroll position.
    pub fn load(&self, title: &str) -> wry::Result<()> {
        self.window.set_title(title);
        self.is_leaving.set(true);
        self.webview.load_url(PAGE_URL)
    }
}

fn build_webview(
    window: &Window,
    proxy: &EventLoopProxy<AppEvent>,
    current: &CurrentFile,
    is_leaving: &Rc<Cell<bool>>,
) -> Result<WebView, Box<dyn Error>> {
    let mut context = WebContext::new(Some(data_folder()?));
    let server = Server::new(current.clone());
    let navigation_file = current.clone();
    let (load_leaving, click_leaving) = (Rc::clone(is_leaving), Rc::clone(is_leaving));
    let (load_proxy, open_proxy) = (proxy.clone(), proxy.clone());

    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_javascript_disabled()
        .with_devtools(false)
        .with_incognito(true)
        .with_general_autofill_enabled(false)
        .with_hotkeys_zoom(true)
        .with_background_color(background(window.theme()))
        .with_asynchronous_custom_protocol(
            protocol::SCHEME.to_owned(),
            move |_, request, responder| {
                server.answer(request.into_parts().0.uri, |answer| {
                    responder.respond(answer)
                });
            },
        )
        .with_navigation_handler(move |url| {
            let shown = if click_leaving.get() {
                Shown::OldDocument
            } else if navigation_file.is_none() {
                Shown::Screen
            } else {
                Shown::Document
            };
            match navigation::decide(&url, shown) {
                Decision::Allow => return true,
                Decision::OpenFile => send(&open_proxy, AppEvent::OpenFile),
                Decision::OpenNote(path) => send(&open_proxy, AppEvent::OpenNote(path)),
                Decision::OpenWeb(url) => send(&open_proxy, AppEvent::OpenWeb(url)),
                Decision::Deny => {}
            }
            if click_leaving.get() {
                // Any click on the old page has stopped the new one from loading.
                send(&open_proxy, AppEvent::LoadAgain);
            }
            false
        })
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_on_page_load_handler(move |event, _| {
            match event {
                // Unlike `Finished`, not sent for a load that was stopped.
                PageLoadEvent::Started => load_leaving.set(false),
                PageLoadEvent::Finished => send(&load_proxy, AppEvent::PageLoaded),
            }
        })
        .with_url(PAGE_URL)
        .build(window)?;
    Ok(webview)
}

/// Seen only until the first page is ready. Must match `--background` in the stylesheet.
fn background(theme: Theme) -> RGBA {
    match theme {
        Theme::Dark => (0x1e, 0x1e, 0x1e, 0xff),
        _ => (0xff, 0xff, 0xff, 0xff),
    }
}

fn send(proxy: &EventLoopProxy<AppEvent>, event: AppEvent) {
    // Fails only when the event loop has ended, and then the window is gone too.
    let _ = proxy.send_event(event);
}

/// The default folder is next to the .exe, which may be read-only.
fn data_folder() -> Result<PathBuf, Box<dyn Error>> {
    let local = env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is not set.")?;
    Ok(PathBuf::from(local).join("MDreader").join("WebView2"))
}
