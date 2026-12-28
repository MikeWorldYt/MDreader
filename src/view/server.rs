//! Answers requests on a thread of its own, so a large file or a slow disk never freezes
//! the window.

use std::io;
use std::sync::mpsc;
use std::thread;

use wry::RequestAsyncResponder;
use wry::http::Uri;

use super::protocol;
use crate::app::CurrentFile;

pub struct Server(mpsc::Sender<(Uri, RequestAsyncResponder)>);

impl Server {
    pub fn start(current: CurrentFile) -> io::Result<Self> {
        let (sender, requests) = mpsc::channel::<(Uri, RequestAsyncResponder)>();
        thread::Builder::new()
            .name("server".to_owned())
            .spawn(move || {
                for (uri, responder) in requests {
                    responder.respond(protocol::respond(&uri, current.get().as_deref()));
                }
            })?;
        Ok(Self(sender))
    }

    pub fn answer(&self, uri: Uri, responder: RequestAsyncResponder) {
        // Fails only if the thread has panicked, which already ends the release program.
        let _ = self.0.send((uri, responder));
    }
}
