//! Decides when to ask the editor page for its text. The answers come later, so an action that
//! needs the latest text waits for the answer to a question asked after it.

use std::time::{Duration, Instant};

/// How much typing a crash of the page or a Windows shutdown can lose.
const INTERVAL: Duration = Duration::from_millis(500);
/// After this the user is asked whether to go on waiting.
const PATIENCE: Duration = Duration::from_secs(4);
const MORE_PATIENCE: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Save,
    View,
    Open,
    Reload,
    Close,
}

impl Action {
    /// Whether the text box may be gone afterwards.
    pub fn leaves_editor(self) -> bool {
        self != Self::Save
    }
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
    /// The last question whose answer had a text, 0 for none of this page.
    received: u64,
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

    /// Runs the action after the answer to the next question.
    pub fn wait(&mut self, action: Action, now: Instant) {
        let waiting = self.waiting.get_or_insert(Waiting {
            question: 0,
            until: now + PATIENCE,
            actions: Vec::new(),
        });
        waiting.question = self.asked + 1;
        if !waiting.actions.contains(&action) {
            waiting.actions.push(action);
        }
    }

    /// Whether to keep the user from typing, because the text box is about to go.
    pub fn is_leaving(&self) -> bool {
        let mut actions = self.waiting.iter().flat_map(|waiting| &waiting.actions);
        actions.any(|action| action.leaves_editor())
    }

    /// Whether the answer is from the current page.
    pub fn accept(&mut self, question: u64) -> bool {
        self.answered = self.answered.max(question);
        question > self.outdated
    }

    pub fn received(&self) -> u64 {
        self.received
    }

    pub fn set_received(&mut self, question: u64) {
        self.received = question;
    }

    /// The actions that waited for this answer.
    pub fn take(&mut self, question: u64) -> Vec<Action> {
        let waiting = self.waiting.take_if(|waiting| waiting.question <= question);
        waiting.map(|waiting| waiting.actions).unwrap_or_default()
    }

    pub fn is_overdue(&self, now: Instant) -> bool {
        self.waiting
            .as_ref()
            .is_some_and(|waiting| waiting.until <= now)
    }

    pub fn wait_longer(&mut self, now: Instant) {
        if let Some(waiting) = &mut self.waiting {
            waiting.until = now + MORE_PATIENCE;
        }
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
        let mut requests = Requests::default();
        let regular = requests.ask();
        requests.wait(Action::Save, Instant::now());
        let latest = requests.ask();
        assert!(requests.accept(regular) && requests.accept(latest));
        assert_eq!(requests.take(regular), []);
        assert_eq!(requests.take(latest), [Action::Save]);
        assert_eq!(requests.take(latest), []);
    }

    #[test]
    fn actions_keep_their_order_and_do_not_repeat() {
        let mut requests = Requests::default();
        for action in [Action::Save, Action::Close, Action::Close] {
            assert_eq!(requests.is_leaving(), requests.asked == 2);
            requests.wait(action, Instant::now());
            requests.ask();
        }
        assert_eq!(requests.take(2), []);
        assert_eq!(requests.take(3), [Action::Save, Action::Close]);
        assert!(!requests.is_leaving());
    }

    #[test]
    fn answers_of_the_page_before_are_ignored() {
        let mut requests = Requests::default();
        requests.wait(Action::Close, Instant::now());
        let old = requests.ask();
        requests.set_received(old);
        requests.stop();
        assert!(!requests.accept(old));
        assert_eq!((requests.received(), requests.wake_at()), (0, None));
        let new = requests.ask();
        assert!(requests.accept(new));
    }

    #[test]
    fn a_page_that_does_not_answer_is_noticed() {
        let now = Instant::now();
        let mut requests = Requests::default();
        requests.start(now);
        assert!(requests.is_due(now));
        requests.wait(Action::Close, now);
        requests.ask();
        assert!(!requests.is_due(now + INTERVAL));
        assert!(!requests.is_overdue(now + INTERVAL));
        assert!(requests.wake_at().is_some_and(|at| at <= now + PATIENCE));
        assert!(requests.is_overdue(now + PATIENCE));
        requests.wait_longer(now + PATIENCE);
        assert!(!requests.is_overdue(now + PATIENCE));
        assert!(requests.is_overdue(now + PATIENCE + MORE_PATIENCE));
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
