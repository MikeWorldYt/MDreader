//! Draws formulas and diagrams in child processes of this program. A small hostile source can
//! overflow the stack, ask for gigabytes or run for minutes, and only a process can be stopped.

mod diagram;
mod formula;
mod lost_text;
mod process;
mod server;
mod stand_ins;
mod syntax;
mod wire;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use process::Process;

pub use process::set_program;
pub use server::run;

const MAX_PROCESSES: usize = 4;
/// For one drawing. A flowchart with 50 crossing arrows takes about this long.
const MAX_TIME: Duration = Duration::from_secs(3);
/// For all drawings of a page, because the page waits for them.
const MAX_PAGE_TIME: Duration = Duration::from_secs(5);
const MAX_PAGE_SIZE: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    InlineFormula,
    BlockFormula,
    Diagram,
}

pub struct Order<'a> {
    pub kind: Kind,
    pub source: &'a str,
}

/// Returns MathML or SVG for each order, and `None` for those that failed or came too late.
/// The result is not safe yet: neither library escapes everything it copies from the source.
pub fn draw(orders: &[Order]) -> Vec<Option<String>> {
    let deadline = Instant::now() + MAX_PAGE_TIME;
    let next = AtomicUsize::new(0);
    let size = AtomicUsize::new(0);
    let drawings = Mutex::new(vec![None; orders.len()]);
    let work = || {
        let mut process = None;
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let now = Instant::now();
            let Some(order) = orders.get(index).filter(|_| now < deadline) else {
                break;
            };
            let drawing = draw_one(&mut process, order, deadline.min(now + MAX_TIME));
            let length = drawing.as_ref().map_or(0, String::len);
            if size.fetch_add(length, Ordering::Relaxed) + length > MAX_PAGE_SIZE {
                break;
            }
            drawings.lock().unwrap_or_else(PoisonError::into_inner)[index] = drawing;
        }
    };
    // Formulas take microseconds, so they do not need more than one process.
    let diagrams = orders.iter().filter(|order| order.kind == Kind::Diagram);
    let processes = diagrams.count().clamp(1, MAX_PROCESSES);
    if !orders.is_empty() {
        thread::scope(|scope| {
            for _ in 0..processes {
                // Without a thread its share is left to the others, or shown as code.
                let _ = thread::Builder::new().spawn_scoped(scope, work);
            }
        });
    }
    drawings
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner)
}

fn draw_one(process: &mut Option<Process>, order: &Order, until: Instant) -> Option<String> {
    if process.is_none() {
        *process = Process::start().ok();
    }
    match process.as_mut()?.draw(order, until) {
        Ok(drawing) => drawing,
        Err(_) => {
            // It crashed or is still busy. Dropping it ends it; the next order starts another.
            *process = None;
            None
        }
    }
}
