//! Draws formulas and diagrams in child processes of this program. A small hostile source can
//! overflow the stack, ask for gigabytes or run for minutes, and only a process can be stopped.

mod chains;
mod diagram;
mod formula;
mod lost_text;
mod process;
mod server;
mod slots;
mod stand_ins;
mod syntax;
mod wire;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use process::Process;
use slots::{Slot, Slots};

pub use process::set_program;
pub use server::run;

/// At the same time, for all pages together.
const MAX_PROCESSES: usize = 4;
static SLOTS: Slots = Slots::new(MAX_PROCESSES);
/// How often a drawing checks whether its page is still wanted.
const PATIENCE: Duration = Duration::from_millis(50);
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

/// Asked from several threads.
pub type IsWanted<'a> = &'a (dyn Fn() -> bool + Sync);

pub struct Order<'a> {
    pub kind: Kind,
    pub source: &'a str,
}

/// Returns MathML or SVG for each order, and `None` for those that failed or came too late.
/// Gives up soon after `is_wanted` turns false.
/// The result is not safe yet: neither library escapes everything it copies from the source.
pub fn draw(orders: &[Order], is_wanted: IsWanted) -> Vec<Option<String>> {
    let deadline = Instant::now() + MAX_PAGE_TIME;
    let next = AtomicUsize::new(0);
    let size = AtomicUsize::new(0);
    let drawings = Mutex::new(vec![None; orders.len()]);
    let work = || {
        let mut process = None;
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            let now = Instant::now();
            let can_start = now < deadline && is_wanted();
            let Some(order) = orders.get(index).filter(|_| can_start) else {
                break;
            };
            let limits = Limits {
                deadline,
                is_wanted,
            };
            let drawing = draw_one(&mut process, order, &limits);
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

fn draw_one(process: &mut Option<Running>, order: &Order, limits: &Limits) -> Option<String> {
    if process.is_none() {
        let slot = limits.wait(limits.deadline, |patience| SLOTS.take(patience))?;
        let started = Process::start().ok()?;
        *process = Some(Running {
            process: started,
            _slot: slot,
        });
    }
    let running = &mut process.as_mut()?.process;
    let until = limits.deadline.min(Instant::now() + MAX_TIME);
    let answer = running
        .ask(order)
        .ok()
        .and_then(|()| limits.wait(until, |patience| running.answer(patience)));
    if let Some(Ok(drawing)) = answer {
        return drawing;
    }
    // It crashed or is still busy. Dropping it ends it; the next order starts another.
    *process = None;
    None
}

struct Running {
    /// Ends before its slot is given back, because fields are dropped in this order.
    process: Process,
    _slot: Slot<'static>,
}

struct Limits<'a> {
    deadline: Instant,
    is_wanted: IsWanted<'a>,
}

impl Limits<'_> {
    /// Tries again until there is a result, time is up or the page is not wanted any more.
    fn wait<T>(&self, until: Instant, mut attempt: impl FnMut(Duration) -> Option<T>) -> Option<T> {
        while (self.is_wanted)() {
            let left = until.saturating_duration_since(Instant::now());
            let result = attempt(left.min(PATIENCE));
            if result.is_some() || left.is_zero() {
                return result;
            }
        }
        None
    }
}
