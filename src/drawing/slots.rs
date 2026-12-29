//! Limits the drawing processes of the whole program. Each page has its own thread, so without
//! this, pressing F5 many times would start new ones for each page.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub struct Slots {
    free: Mutex<usize>,
    freed: Condvar,
}

/// The right to run one process, given back when dropped.
pub struct Slot<'a>(&'a Slots);

impl Slots {
    pub const fn new(count: usize) -> Self {
        Self {
            free: Mutex::new(count),
            freed: Condvar::new(),
        }
    }

    /// `None` when none becomes free within `patience`.
    pub fn take(&self, patience: Duration) -> Option<Slot<'_>> {
        let (mut free, _) = self
            .freed
            .wait_timeout_while(self.lock(), patience, |free| *free == 0)
            .unwrap_or_else(PoisonError::into_inner);
        *free = free.checked_sub(1)?;
        Some(Slot(self))
    }

    fn lock(&self) -> MutexGuard<'_, usize> {
        self.free.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self.0.lock() += 1;
        self.0.freed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn slots_are_limited_and_given_back() {
        let slots = Slots::new(2);
        let first = slots.take(Duration::ZERO);
        let second = slots.take(Duration::ZERO);
        assert!(first.is_some() && second.is_some());
        assert!(slots.take(Duration::from_millis(20)).is_none());
        thread::scope(|scope| {
            let waiting = scope.spawn(|| slots.take(Duration::from_secs(10)).is_some());
            drop(first);
            assert!(waiting.join().expect("no panic"));
        });
        drop(second);
        assert_eq!(*slots.lock(), 2);
    }
}
