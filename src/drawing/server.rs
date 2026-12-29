//! The side that runs in the child process: draws what it is asked until its input ends.

use std::io;
use std::{panic, process};

use super::{Kind, diagram, formula, wire};

pub const DONE: u8 = 1;
const FAILED: u8 = 0;

/// Ends when the program that started this process closes the other end.
pub fn run() {
    // A normal exit, because an abort would be reported to the user as a crash.
    panic::set_hook(Box::new(|_| process::exit(1)));
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    while let Ok((tag, source)) = wire::read(&mut input) {
        let drawing = match Kind::from_tag(tag) {
            Some(Kind::InlineFormula) => formula::mathml(&source, false),
            Some(Kind::BlockFormula) => formula::mathml(&source, true),
            Some(Kind::Diagram) => diagram::svg(&source),
            None => None,
        };
        let drawing = drawing.filter(|drawing| drawing.len() <= wire::MAX_LENGTH);
        let tag = if drawing.is_some() { DONE } else { FAILED };
        if wire::write(&mut output, tag, &drawing.unwrap_or_default()).is_err() {
            return;
        }
    }
}

impl Kind {
    pub fn tag(self) -> u8 {
        match self {
            Self::InlineFormula => b'i',
            Self::BlockFormula => b'b',
            Self::Diagram => b'd',
        }
    }

    fn from_tag(tag: u8) -> Option<Self> {
        [Self::InlineFormula, Self::BlockFormula, Self::Diagram]
            .into_iter()
            .find(|kind| kind.tag() == tag)
    }
}
