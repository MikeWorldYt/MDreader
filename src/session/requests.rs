//! Decides when to ask the editor page for its text. The answers come later, so an action that
//! needs the latest text waits for the answer to a question asked after it.

use std::time::{Duration, Instant};

/// How much typing a crash of the page or a Windows shutdown can lose.
const INTERVAL: Duration = Duration::from_millis(500);
/// A page that needs longer than this to answer does not work any more.
const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Save,
    View,
    Open,
    Reload,
    Close,
}

struct Waiting {
    question: u64,
    until: Instant,
    actions: Vec<Action>,
}

#[derive(Default)]
pub struct Requests {
    asked: u64,
    answered: u64,
    /// Answers up to this one belong to a page that is gone.
    outdated: u64,
    next: Option<Instant>,
    waiting: Option<Waiting>,
}

impl Requests {
    /// Forgets the page before, and asks nothing until `start`.
    pub fn stop(&mut self) {
        *self = Self {
            asked: self.asked,
            answered: self.asked,
            outdated: self.asked,
            ..Self::default()
        };
    }

    pub fn start(&mut self, now: Instant) {
        self.next = Some(now);
    }

    /// The number of a new question.
    pub fn ask(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// Whether it is time for a question. A slow page is not asked again before it answers.
    pub fn is_due(&mut self, now: Instant) -> bool {
        if self.next.is_none_or(|next| now < next) {
            return false;
        }
        self.next = Some(now + INTERVAL);
        self.answered == self.asked
    }

    /// Runs the action after the answer to `question`.
    pub fn wait(&mut self, action: Action, question: u64, now: Instant) {
        let waiting = self.waiting.get_or_insert(Waiting {
            question,
            until: now + PATIENCE,
            actions: Vec::new(),
        });
        waiting.question = question;
        if !waiting.actions.contains(&action) {
            waiting.actions.push(action);
        }
    }

    /// `None` for an answer that must be ignored, else the actions that waited for it.
    pub fn answer(&mut self, question: u64) -> Option<Vec<Action>> {
        if question <= self.outdated {
            return None;
        }
        self.answered = self.answered.max(question);
        let waiting = self.waiting.take_if(|waiting| waiting.question <= question);
        Some(waiting.map(|waiting| waiting.actions).unwrap_or_default())
    }

    /// The actions that have waited too long.
    pub fn overdue(&mut self, now: Instant) -> Vec<Action> {
        let waiting = self.waiting.take_if(|waiting| waiting.until <= now);
        waiting.map(|waiting| waiting.actions).unwrap_or_default()
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let until = self.waiting.as_ref().map(|waiting| waiting.until);
        self.next.into_iter().chain(until).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_wait_for_a_question_asked_after_them() {
        let now = Instant::now();
        let mut requests = Requests::default();
        let regular = requests.ask();
        let latest = requests.ask();
        requests.wait(Action::Save, latest, now);
        assert_eq!(requests.answer(regular), Some(vec![]));
        assert_eq!(requests.answer(latest), Some(vec![Action::Save]));
        assert_eq!(requests.answer(latest), Some(vec![]));
    }

    #[test]
    fn actions_keep_their_order_and_do_not_repeat() {
        let now = Instant::now();
        let mut requests = Requests::default();
        for action in [Action::Save, Action::Close, Action::Close] {
            let question = requests.ask();
            requests.wait(action, question, now);
        }
        assert_eq!(requests.answer(2), Some(vec![]));
        assert_eq!(requests.answer(3), Some(vec![Action::Save, Action::Close]));
    }

    #[test]
    fn answers_of_the_page_before_are_ignored() {
        let mut requests = Requests::default();
        let old = requests.ask();
        requests.wait(Action::Close, old, Instant::now());
        requests.stop();
        assert_eq!(requests.answer(old), None);
        assert_eq!(requests.wake_at(), None);
        let new = requests.ask();
        assert_eq!(requests.answer(new), Some(vec![]));
    }

    #[test]
    fn a_page_that_does_not_answer_holds_nothing_up() {
        let now = Instant::now();
        let mut requests = Requests::default();
        requests.start(now);
        assert!(requests.is_due(now));
        let question = requests.ask();
        requests.wait(Action::Close, question, now);
        assert!(!requests.is_due(now + INTERVAL));
        assert_eq!(requests.overdue(now + INTERVAL), []);
        assert!(requests.wake_at().is_some_and(|at| at <= now + PATIENCE));
        assert_eq!(requests.overdue(now + PATIENCE), [Action::Close]);
        assert_eq!(requests.overdue(now + PATIENCE), []);
    }

    #[test]
    fn asks_regularly_once_started() {
        let now = Instant::now();
        let mut requests = Requests::default();
        assert!(!requests.is_due(now));
        requests.start(now);
        assert!(requests.is_due(now));
        assert!(!requests.is_due(now));
        assert!(requests.is_due(now + INTERVAL));
    }
}
