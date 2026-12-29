//! Makes the Tab key write a tab in the text box, as in any text editor.

use std::cell::Cell;
use std::rc::Rc;

use tao::event_loop::EventLoopProxy;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_MOVE_FOCUS_REASON, COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT,
};
use webview2_com::MoveFocusRequestedEventHandler;
use wry::{WebView, WebViewExtWindows};

use super::navigation::Shown;
use crate::app::AppEvent;

/// The text box is the last place that takes the focus, so Tab tries to leave the page.
/// Nothing else in the window wants it, and there the key should write a tab.
pub fn attach(
    webview: &WebView,
    shown: Rc<Cell<Shown>>,
    proxy: EventLoopProxy<AppEvent>,
) -> windows::core::Result<()> {
    let handler = MoveFocusRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args.filter(|_| shown.get() == Shown::Editor) else {
            return Ok(());
        };
        let mut reason = COREWEBVIEW2_MOVE_FOCUS_REASON::default();
        // SAFETY: `args` is valid during the callback and `reason` is a live local.
        unsafe {
            args.Reason(&mut reason)?;
            args.SetHandled(true)?;
        }
        if reason == COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT {
            let _ = proxy.send_event(AppEvent::InsertTab);
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: called on the UI thread that owns the controller; `token` outlives the call.
    unsafe {
        webview
            .controller()
            .add_MoveFocusRequested(&handler, &mut token)
    }
}
