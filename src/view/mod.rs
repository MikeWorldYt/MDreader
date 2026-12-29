//! Builds the native window and the locked-down webview inside it.

pub mod editor;
mod keys;
pub mod navigation;
pub mod protocol;
mod server;
mod shutdown;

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

use crate::app::AppEvent;
use crate::content::Current;
use crate::session::Action;
use navigation::{Decision, Shown};
use server::Server;
use shutdown::Shutdown;

const ORIGIN: &str = "http://mdreader.localhost";
/// The number `winresource` gives to the icon in the .exe.
const ICON_ID: u16 = 1;

pub struct View {
    // Declared before the window: fields drop in order, and the webview lives inside it.
    webview: WebView,
    window: Window,
    shown: Rc<Cell<Shown>>,
    shutdown: Shutdown,
    proxy: EventLoopProxy<AppEvent>,
}

impl View {
    pub fn new(
        event_loop: &EventLoop<AppEvent>,
        title: &str,
        current: &Current,
    ) -> Result<Self, Box<dyn Error>> {
        // Hidden until the first page is ready, to avoid a white flash in dark mode.
        let window = WindowBuilder::new()
            .with_title(title)
            .with_inner_size(LogicalSize::new(900.0, 800.0))
            .with_visible(false)
            .build(event_loop)?;
        set_icons(&window);
        let shown = Rc::new(Cell::new(Shown::OldPage));
        let proxy = event_loop.create_proxy();
        let webview = build_webview(&window, &proxy, current, &shown)?;
        keys::attach(&webview, proxy.clone())?;
        keys::attach_tab(&webview, Rc::clone(&shown), proxy.clone())?;
        let shutdown = Shutdown::watch(&window, proxy.clone());
        Ok(Self {
            webview,
            window,
            shown,
            shutdown,
            proxy,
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
    pub fn load(&self, address: &str) -> wry::Result<()> {
        self.shown.set(Shown::OldPage);
        self.webview.load_url(&format!("{ORIGIN}{address}"))
    }

    /// The page stays as it is, but reading the file again does not lose text any more.
    pub fn text_is_saved(&self) {
        if self.shown.get() == Shown::Unsaved {
            self.shown.set(Shown::Document);
        }
    }

    /// The answer comes as `AppEvent::EditorText` with the same number.
    pub fn read_editor(&self, address: &str, question: u64) -> wry::Result<()> {
        let proxy = self.proxy.clone();
        let script = editor::read_script(&format!("{ORIGIN}{address}"));
        self.webview
            .evaluate_script_with_callback(&script, move |result| {
                send(
                    &proxy,
                    AppEvent::EditorText(question, editor::parse(&result)),
                );
            })
    }

    pub fn insert_tab(&self) {
        if self.shown.get() == Shown::Editor {
            // Without it the key does nothing, which the user can see.
            let _ = self.webview.evaluate_script(editor::INSERT_TAB);
        }
    }

    pub fn block_shutdown(&self, is_blocked: bool) {
        self.shutdown.block(is_blocked);
    }
}

fn build_webview(
    window: &Window,
    proxy: &EventLoopProxy<AppEvent>,
    current: &Current,
    shown: &Rc<Cell<Shown>>,
) -> Result<WebView, Box<dyn Error>> {
    let mut context = WebContext::new(Some(data_folder()?));
    let server = Arc::new(Server::new(current.clone()));
    let load_server = Arc::clone(&server);
    let (load_shown, click_shown) = (Rc::clone(shown), Rc::clone(shown));
    let (load_proxy, open_proxy) = (proxy.clone(), proxy.clone());
    let current = current.clone();
    let first_page = format!("{ORIGIN}{}", current.get().address());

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
            let is_loading = shown == Shown::OldPage;
            if is_loading && url.strip_prefix(ORIGIN) == Some(current.get().address().as_str()) {
                return true;
            }
            let request = |action| send(&open_proxy, AppEvent::Request(action));
            match navigation::decide(&url, shown) {
                Decision::Allow => return true,
                Decision::OpenFile => request(Action::Open),
                Decision::Reload => request(Action::Reload),
                Decision::ToggleEditor => send(&open_proxy, AppEvent::ToggleEditor),
                Decision::OpenNote(path) => send(&open_proxy, AppEvent::OpenNote(path)),
                Decision::OpenWeb(url) => send(&open_proxy, AppEvent::OpenWeb(url)),
                Decision::Deny => {}
            }
            if is_loading {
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
                PageLoadEvent::Started => load_shown.set(load_server.shown()),
                PageLoadEvent::Finished => send(&load_proxy, AppEvent::PageLoaded),
            }
        })
        .with_url(first_page)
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
