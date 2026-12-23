//! Problems that come up on their own: a download that stops, a torrent nobody shares, a
//! link opened from outside that doesn't work. They're kept here until the window has
//! shown them, as it may be closed, and each one is shown once.

use std::{collections::HashSet, sync::Mutex};

use serde::Serialize;

use crate::errors::UserError;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// Which problem this is: the same one isn't shown twice
    pub key: String,
    #[serde(flatten)]
    pub error: UserError,
    pub name: Option<String>,
    /// The torrent in the list it's about
    pub torrent: Option<usize>,
    /// The link still being opened it's about
    pub pending: Option<u64>,
}

#[derive(Default)]
pub struct Problems(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    open: Vec<Problem>,
    known: HashSet<String>,
}

impl Problems {
    /// Keeps a problem for the window. Returns false if it was already reported.
    pub fn report(&self, problem: Problem) -> bool {
        let mut inner = self.0.lock().unwrap();
        let new = inner.known.insert(problem.key.clone());
        if new {
            inner.open.push(problem);
        }
        new
    }

    /// The user has seen it. It stays known, so it isn't shown again.
    pub fn dismiss(&self, key: &str) {
        self.0.lock().unwrap().open.retain(|p| p.key != key);
    }

    /// It's over: if it happens again, it's shown again
    pub fn solved(&self, key: &str) {
        let mut inner = self.0.lock().unwrap();
        if inner.known.remove(key) {
            inner.open.retain(|p| p.key != key);
        }
    }

    pub fn open(&self) -> Vec<Problem> {
        self.0.lock().unwrap().open.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_problem_is_shown_once_until_it_happens_again() {
        let problems = Problems::default();
        let full = || Problem {
            key: "error:a".into(),
            error: crate::errors::download_error("disk"),
            name: None,
            torrent: Some(1),
            pending: None,
        };
        assert!(problems.report(full()));
        assert!(!problems.report(full()));
        assert_eq!(problems.open().len(), 1);
        problems.dismiss("error:a");
        assert!(!problems.report(full()));
        assert!(problems.open().is_empty());
        problems.solved("error:a");
        assert!(problems.report(full()));
        // Solved by itself before anyone saw it
        problems.solved("error:a");
        assert!(problems.open().is_empty());
    }
}
