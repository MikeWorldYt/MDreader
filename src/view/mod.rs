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
use std::sync::Arc;

use tao::dpi::LogicalSize;
use tao::event_loop::{EventLoop, EventLoopProxy};
use tao::platform::windows::{IconExtWindows, WindowExtWindows};
use tao::window::{Icon, Theme, Window, WindowBuilder};
use wry::{NewWindowResponse, PageLoadEvent, RGBA, WebContext, WebView, WebViewBuilder};

use crate::app::{AppEvent, CurrentFile};
use navigation::{Decision, Shown};
use server::Server;

const PAGE_URL: &str = "http://mdreader.localhost/";
/// The number `winresource` gives to the icon in the .exe.
const ICON_ID: u16 = 1;

pub struct View {
    // Declared before the window: fields drop in order, and the webview lives inside it.
    webview: WebView,
    window: Window,
    shown: Rc<Cell<Shown>>,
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
        set_icons(&window);
        let shown = Rc::new(Cell::new(Shown::Document));
        let proxy = event_loop.create_proxy();
        let webview = build_webview(&window, &proxy, current, &shown)?;
        keys::attach(&webview, proxy)?;
        Ok(Self {
            webview,
            window,
            shown,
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
        self.shown.set(Shown::OldDocument);
        self.webview.load_url(PAGE_URL)
    }
}

fn build_webview(
    window: &Window,
    proxy: &EventLoopProxy<AppEvent>,
    current: &CurrentFile,
    shown: &Rc<Cell<Shown>>,
) -> Result<WebView, Box<dyn Error>> {
    let mut context = WebContext::new(Some(data_folder()?));
    let server = Arc::new(Server::new(current.clone()));
    let load_server = Arc::clone(&server);
    let (load_shown, click_shown) = (Rc::clone(shown), Rc::clone(shown));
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
            let shown = click_shown.get();
            match navigation::decide(&url, shown) {
                Decision::Allow => return true,
                Decision::OpenFile => send(&open_proxy, AppEvent::OpenFile),
                Decision::OpenNote(path) => send(&open_proxy, AppEvent::OpenNote(path)),
                Decision::OpenWeb(url) => send(&open_proxy, AppEvent::OpenWeb(url)),
                Decision::Deny => {}
            }
            if shown == Shown::OldDocument {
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
                PageLoadEvent::Started => load_shown.set(if load_server.is_screen() {
                    Shown::Screen
                } else {
                    Shown::Document
                }),
                PageLoadEvent::Finished => send(&load_proxy, AppEvent::PageLoaded),
            }
        })
        .with_url(PAGE_URL)
        .build(window)?;
    Ok(webview)
}

/// Windows would otherwise show a generic icon in the title bar and the taskbar.
fn set_icons(window: &Window) {
    let icon = |size: f64| {
        let size = LogicalSize::new(size, size).to_physical(window.scale_factor());
        Icon::from_resource(ICON_ID, Some(size)).ok()
    };
    window.set_window_icon(icon(16.0));
    window.set_taskbar_icon(icon(32.0));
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
