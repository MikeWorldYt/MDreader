//! Answers requests away from the window thread, so a large file or a slow disk never freezes
//! the window. Each page has a thread of its own, so it never waits for the page before it.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::{io, thread};

use wry::http::{Response, Uri};

use super::navigation::Shown;
use super::protocol;
use crate::content::{Content, Current};
use crate::drawing::IsWanted;

type Answer = Response<Cow<'static, [u8]>>;
/// Gets the address, the content of the page, and whether the page is still wanted.
type Handler = dyn Fn(&Uri, &Content, IsWanted) -> Answer + Send + Sync;

struct Job {
    uri: Uri,
    reply: Box<dyn FnOnce(Answer) + Send>,
}

pub struct Server {
    current: Current,
    handler: Arc<Handler>,
    page: Mutex<Option<Page>>,
}

impl Server {
    pub fn new(current: Current) -> Self {
        Self::with_handler(current, protocol::respond)
    }

    fn with_handler(
        current: Current,
        handler: impl Fn(&Uri, &Content, IsWanted) -> Answer + Send + Sync + 'static,
    ) -> Self {
        Self {
            current,
            handler: Arc::new(handler),
            page: Mutex::default(),
        }
    }

    /// What the last page answered is.
    pub fn shown(&self) -> Shown {
        match &*self.page() {
            Some(page) if page.is_screen.load(Ordering::Relaxed) => Shown::Screen,
            Some(page) => match *page.content {
                Content::Editor(..) => Shown::Editor,
                Content::Unsaved(_) => Shown::Unsaved,
                Content::Nothing | Content::File(_) => Shown::Document,
            },
            None => Shown::Document,
        }
    }

    fn page(&self) -> MutexGuard<'_, Option<Page>> {
        self.page.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn answer(&self, uri: Uri, reply: impl FnOnce(Answer) + Send + 'static) {
        let reply = Box::new(reply);
        let mut page = self.page();
        let current = self.current.get();
        if protocol::is_page(&uri, &current) {
            // Replacing the old page also gives up all its requests.
            *page = Page::start(current, Arc::clone(&self.handler)).ok();
        }
        let job = Job { uri, reply };
        let unanswered = match &*page {
            Some(page) => page.jobs.send(job).err().map(|SendError(job)| job),
            None => Some(job),
        };
        if let Some(job) = unanswered {
            (job.reply)(protocol::not_found());
        }
    }
}

/// The thread that answers for one page: first the page itself, then its images and diagrams.
struct Page {
    jobs: mpsc::Sender<Job>,
    content: Arc<Content>,
    is_wanted: Arc<AtomicBool>,
    is_screen: Arc<AtomicBool>,
}

impl Page {
    fn start(content: Arc<Content>, handler: Arc<Handler>) -> io::Result<Self> {
        let (jobs, received) = mpsc::channel::<Job>();
        let is_wanted = Arc::new(AtomicBool::new(true));
        let is_screen = Arc::new(AtomicBool::new(false));
        let file = Arc::clone(&content);
        let (wanted, screen) = (Arc::clone(&is_wanted), Arc::clone(&is_screen));
        thread::Builder::new()
            .name("page".to_owned())
            .spawn(move || {
                let is_wanted = || wanted.load(Ordering::Relaxed);
                let mut diagrams = protocol::Diagrams::default();
                for job in received {
                    let answer = if is_wanted() {
                        protocol::diagram(&job.uri, &diagrams)
                            .unwrap_or_else(|| handler(&job.uri, &file, &is_wanted))
                    } else {
                        protocol::not_found()
                    };
                    if answer.extensions().get::<protocol::Screen>().is_some() {
                        screen.store(true, Ordering::Relaxed);
                    }
                    if let Some(drawn) = answer.extensions().get::<protocol::Diagrams>() {
                        diagrams = drawn.clone();
                    }
                    (job.reply)(answer);
                }
            })?;
        Ok(Self {
            jobs,
            content,
            is_wanted,
            is_screen,
        })
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.is_wanted.store(false, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    use super::*;
    use crate::document::Document;

    const PATIENCE: Duration = Duration::from_secs(10);

    fn ask(server: &Server, path: &str) -> Receiver<u16> {
        let (sender, status) = mpsc::channel();
        let uri = format!("mdreader://localhost{path}").parse::<Uri>();
        server.answer(uri.expect("valid address"), move |answer| {
            let _ = sender.send(answer.status().as_u16());
        });
        status
    }

    /// The first request stays busy until the returned sender is used or dropped.
    fn server_with_a_slow_start() -> (Server, mpsc::Sender<()>, Receiver<String>) {
        let (finish, finished) = mpsc::channel::<()>();
        let (started, starts) = mpsc::channel();
        let slow = Mutex::new(Some(finished));
        let server = Server::with_handler(Current::default(), move |uri, _, is_wanted| {
            let _ = started.send(uri.path().to_owned());
            let slow = slow.lock().expect("not poisoned").take();
            if let Some(finished) = slow {
                let _ = finished.recv();
            }
            if is_wanted() {
                Response::new(Cow::default())
            } else {
                protocol::not_found()
            }
        });
        (server, finish, starts)
    }

    #[test]
    fn a_slow_page_does_not_delay_the_next() {
        let (server, finish, starts) = server_with_a_slow_start();
        let slow = ask(&server, "/");
        assert_eq!(starts.recv_timeout(PATIENCE).as_deref(), Ok("/"));
        let next = ask(&server, "/");
        assert_eq!(next.recv_timeout(PATIENCE), Ok(200));
        assert!(slow.try_recv().is_err());
        drop(finish);
        assert_eq!(slow.recv_timeout(PATIENCE), Ok(404));
    }

    #[test]
    fn a_new_page_drops_the_images_that_still_wait() {
        let (server, finish, starts) = server_with_a_slow_start();
        let old = ["/", "/img", "/img"].map(|path| ask(&server, path));
        assert_eq!(starts.recv_timeout(PATIENCE).as_deref(), Ok("/"));
        let new = ["/", "/img"].map(|path| ask(&server, path));
        for status in new {
            assert_eq!(status.recv_timeout(PATIENCE), Ok(200));
        }
        drop(finish);
        for status in old {
            assert_eq!(status.recv_timeout(PATIENCE), Ok(404));
        }
        drop(server);
        assert_eq!(starts.iter().collect::<Vec<_>>(), ["/", "/img"]);
    }

    #[test]
    fn knows_what_the_last_page_is() {
        let current = Current::default();
        let server = Server::new(current.clone());
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/basic.md");
        let text = || Document::new(&file, "text");
        for (content, shown) in [
            (Content::Nothing, Shown::Screen),
            (Content::File(file.clone()), Shown::Document),
            (Content::Editor(text(), 1), Shown::Editor),
            (Content::Unsaved(text()), Shown::Unsaved),
        ] {
            let address = content.address();
            current.set(content);
            for path in [&address, "/style.css"] {
                assert_eq!(ask(&server, path).recv_timeout(PATIENCE), Ok(200));
                assert_eq!(server.shown(), shown);
            }
        }
    }
}
