//! Keeps Windows from shutting down while there is unsaved text. `tao` does not ask the
//! program, so the messages are taken from the window directly.

use std::cell::Cell;
use std::rc::Rc;

use tao::event_loop::EventLoopProxy;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{WM_NCDESTROY, WM_QUERYENDSESSION};
use windows::core::w;

use crate::app::AppEvent;
use crate::session::Action;

const SUBCLASS_ID: usize = 1;

struct Guard {
    is_blocked: Rc<Cell<bool>>,
    proxy: EventLoopProxy<AppEvent>,
}

pub struct Shutdown {
    window: HWND,
    is_blocked: Rc<Cell<bool>>,
}

impl Shutdown {
    pub fn watch(window: &Window, proxy: EventLoopProxy<AppEvent>) -> Self {
        let window = HWND(window.hwnd() as _);
        let is_blocked = Rc::new(Cell::new(false));
        let guard = Box::into_raw(Box::new(Guard {
            is_blocked: Rc::clone(&is_blocked),
            proxy,
        }));
        // SAFETY: called on the thread of the window. `on_message` frees the guard at the end.
        let is_watched =
            unsafe { SetWindowSubclass(window, Some(on_message), SUBCLASS_ID, guard as usize) };
        if !is_watched.as_bool() {
            // SAFETY: nobody else has received the pointer.
            drop(unsafe { Box::from_raw(guard) });
        }
        Self { window, is_blocked }
    }

    pub fn block(&self, is_blocked: bool) {
        if self.is_blocked.replace(is_blocked) == is_blocked {
            return;
        }
        // The text is only an explanation, so a failure changes nothing.
        // SAFETY: called on the thread of the window, which outlives `self` in `View`.
        let _ = unsafe {
            if is_blocked {
                ShutdownBlockReasonCreate(self.window, w!("There are unsaved changes."))
            } else {
                ShutdownBlockReasonDestroy(self.window)
            }
        };
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    guard: usize,
) -> LRESULT {
    let guard = guard as *mut Guard;
    match message {
        WM_QUERYENDSESSION => {
            // SAFETY: the guard lives until the window is destroyed.
            let guard = unsafe { &*guard };
            if guard.is_blocked.get() {
                // Asks what to do with the text, for a user who goes back to the desktop.
                let _ = guard.proxy.send_event(AppEvent::Request(Action::Close));
                return LRESULT(0);
            }
        }
        // SAFETY: the last message of a window; the guard is not used after it.
        WM_NCDESTROY => unsafe {
            let _ = RemoveWindowSubclass(window, Some(on_message), SUBCLASS_ID);
            drop(Box::from_raw(guard));
        },
        _ => {}
    }
    // SAFETY: passes the message on as it came.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}
