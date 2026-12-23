//! Links being opened. A magnet link has no name or files until someone who shares it
//! answers, which can take a while or never happen, so the window lists it meanwhile and
//! it can be cancelled.

use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

use serde::Serialize;
use tokio::sync::Notify;

use crate::{
    errors::coded,
    links::{self, Link},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingView {
    pub id: u64,
    pub name: String,
    /// A magnet link looking for peers, or a web link being downloaded
    pub magnet: bool,
    pub seconds: u64,
    /// Made for browsers or web servers, see links::is_web_only
    pub web_only: bool,
}

struct Entry {
    id: u64,
    name: String,
    link: Link,
    since: Instant,
    web_only: bool,
    cancel: Arc<Notify>,
}

#[derive(Default)]
pub struct Pending(Mutex<(u64, Vec<Entry>)>);

/// Takes the link off the list when it's done, however it ends
pub struct Guard<'a> {
    pending: &'a Pending,
    id: u64,
    cancel: Arc<Notify>,
}

impl Pending {
    pub fn start(&self, link: &Link, source: &str) -> anyhow::Result<Guard<'_>> {
        let mut inner = self.0.lock().unwrap();
        if inner.1.iter().any(|e| same_target(&e.link, link)) {
            return Err(coded("already-adding", "already being added"));
        }
        inner.0 += 1;
        let id = inner.0;
        let cancel = Arc::new(Notify::new());
        inner.1.push(Entry {
            id,
            name: links::display_name(link),
            link: link.clone(),
            since: Instant::now(),
            web_only: links::is_web_only(source),
            cancel: cancel.clone(),
        });
        Ok(Guard {
            pending: self,
            id,
            cancel,
        })
    }

    pub fn cancel(&self, id: u64) {
        let inner = self.0.lock().unwrap();
        if let Some(entry) = inner.1.iter().find(|e| e.id == id) {
            // Kept for the task if it isn't waiting yet
            entry.cancel.notify_one();
        }
    }

    pub fn list(&self) -> Vec<PendingView> {
        let inner = self.0.lock().unwrap();
        inner
            .1
            .iter()
            .map(|e| PendingView {
                id: e.id,
                name: e.name.clone(),
                magnet: matches!(e.link, Link::Magnet(_)),
                seconds: e.since.elapsed().as_secs(),
                web_only: e.web_only,
            })
            .collect()
    }
}

impl Guard<'_> {
    /// Runs the work until it ends or the user cancels it
    pub async fn run<T>(
        &self,
        work: impl std::future::Future<Output = anyhow::Result<T>>,
    ) -> anyhow::Result<T> {
        tokio::select! {
            result = work => result,
            _ = self.cancel.notified() => Err(coded("cancelled", "cancelled")),
        }
    }
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.pending.0.lock().unwrap().1.retain(|e| e.id != self.id);
    }
}

/// The same magnet with other trackers is still the same torrent
fn same_target(a: &Link, b: &Link) -> bool {
    match (a, b) {
        (Link::Magnet(a), Link::Magnet(b)) => a.split('&').next() == b.split('&').next(),
        _ => a == b,
    }
}
