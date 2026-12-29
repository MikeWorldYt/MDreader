//! Tells the program when the process that shows the page has ended. `wry` does not.

use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
};
use webview2_com::ProcessFailedEventHandler;
use wry::{WebView, WebViewExtWindows};

use crate::app::AppEvent;

pub fn watch(webview: &WebView, proxy: EventLoopProxy<AppEvent>) -> windows::core::Result<()> {
    let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let Some(args) = args {
            // SAFETY: `args` is valid during the callback and `kind` is a live local.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                let _ = proxy.send_event(AppEvent::PageCrashed);
            }
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: called on the UI thread that owns the controller; `token` outlives the call.
    unsafe {
        webview
            .controller()
            .CoreWebView2()?
            .add_ProcessFailed(&handler, &mut token)
    }
}
