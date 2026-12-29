//! App shortcuts. The webview has the keyboard focus and `wry` does not expose its keys,
//! so they are taken from WebView2 directly.

use std::cell::Cell;
use std::rc::Rc;

use tao::event_loop::EventLoopProxy;
use webview2_com::AcceleratorKeyPressedEventHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_PHYSICAL_KEY_STATUS, ICoreWebView2AcceleratorKeyPressedEventArgs,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_E, VK_F5, VK_MENU, VK_O, VK_R, VK_S, VK_SHIFT, VK_W,
};
use wry::{WebView, WebViewExtWindows};

use super::navigation::Shown;
use crate::app::AppEvent;
use crate::session::Action;

pub fn attach(
    webview: &WebView,
    shown: Rc<Cell<Shown>>,
    proxy: EventLoopProxy<AppEvent>,
) -> windows::core::Result<()> {
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        if let Some(args) = args {
            handle(&args, shown.get(), &proxy)?;
        }
        Ok(())
    }));
    let mut token = 0;
    // SAFETY: called on the UI thread that owns the controller; `token` outlives the call.
    unsafe {
        webview
            .controller()
            .add_AcceleratorKeyPressed(&handler, &mut token)
    }
}

fn handle(
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
    shown: Shown,
    proxy: &EventLoopProxy<AppEvent>,
) -> windows::core::Result<()> {
    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
    let mut key = 0;
    let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
    // SAFETY: `args` is valid during the callback and the out-pointers are live locals.
    unsafe {
        args.KeyEventKind(&mut kind)?;
        args.VirtualKey(&mut key)?;
        args.PhysicalKeyStatus(&mut status)?;
    }
    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
        return Ok(());
    }
    let event = if reloads(key, is_down(VK_CONTROL)) && has_text(shown) {
        Some(AppEvent::Request(Action::Reload))
    } else if only_ctrl_is_down() {
        shortcut(key)
    } else {
        None
    };
    let Some(event) = event else {
        return Ok(());
    };
    // SAFETY: as above.
    unsafe { args.SetHandled(true)? };
    // Holding the key down must not queue several dialogs.
    if !status.WasKeyDown.as_bool() {
        // A dialog opened inside a WebView2 callback would block it, so only post an event.
        let _ = proxy.send_event(event);
    }
    Ok(())
}

/// Whether a reload must ask first. The navigation handler cannot always tell: at a heading, a
/// reload has the same address as a click on the link to it.
fn has_text(shown: Shown) -> bool {
    matches!(shown, Shown::Editor | Shown::Unsaved)
}

fn reloads(key: u32, has_ctrl: bool) -> bool {
    key == u32::from(VK_F5.0) || has_ctrl && key == u32::from(VK_R.0)
}

fn shortcut(key: u32) -> Option<AppEvent> {
    match u16::try_from(key).map(VIRTUAL_KEY) {
        Ok(VK_E) => Some(AppEvent::ToggleEditor),
        Ok(VK_O) => Some(AppEvent::Request(Action::Open)),
        Ok(VK_S) => Some(AppEvent::Request(Action::Save)),
        Ok(VK_W) => Some(AppEvent::Request(Action::Close)),
        _ => None,
    }
}

/// AltGr is reported as Ctrl+Alt, so Alt must be up.
fn only_ctrl_is_down() -> bool {
    is_down(VK_CONTROL) && !is_down(VK_MENU) && !is_down(VK_SHIFT)
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: no preconditions; the high bit means the key is down.
    unsafe { GetKeyState(i32::from(key.0)) < 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_keys_are_shortcuts() {
        for (key, event) in [
            (VK_E, AppEvent::ToggleEditor),
            (VK_O, AppEvent::Request(Action::Open)),
            (VK_S, AppEvent::Request(Action::Save)),
            (VK_W, AppEvent::Request(Action::Close)),
        ] {
            assert_eq!(shortcut(u32::from(key.0)), Some(event));
        }
        assert_eq!(shortcut(u32::from(b'P')), None);
        assert_eq!(shortcut(u32::MAX), None);
    }

    #[test]
    fn knows_the_keys_that_reload() {
        assert!(reloads(u32::from(VK_F5.0), false) && reloads(u32::from(VK_F5.0), true));
        assert!(reloads(u32::from(VK_R.0), true) && !reloads(u32::from(VK_R.0), false));
    }
}
