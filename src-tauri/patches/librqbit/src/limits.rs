use arc_swap::ArcSwapOption;
use governor::DefaultDirectRateLimiter as RateLimiter;
use governor::Quota;
use serde::Deserialize;
use serde::Serialize;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::Notify;

use librqbit_core::constants::CHUNK_SIZE;

#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LimitsConfig {
    pub upload_bps: Option<NonZeroU32>,
    pub download_bps: Option<NonZeroU32>,
}

struct Limit {
    limiter: ArcSwapOption<RateLimiter>,
    // Flowbit patch: wakes those waiting for the old limit
    changed: Notify,
    current_bps: std::sync::atomic::AtomicU32,
}

impl Limit {
    fn new_inner(bps: Option<NonZeroU32>) -> Option<Arc<RateLimiter>> {
        let bps = bps?;
        // Flowbit patch: at least one chunk at a time. With less than that a chunk never fits,
        // and acquire() fails, which ends the connection it's for.
        let burst = bps.max(NonZeroU32::new(CHUNK_SIZE)?);
        Some(Arc::new(RateLimiter::direct(
            Quota::per_second(bps).allow_burst(burst),
        )))
    }

    fn new(bps: Option<NonZeroU32>) -> Self {
        use std::sync::atomic::AtomicU32;
        Self {
            limiter: ArcSwapOption::new(Self::new_inner(bps)),
            changed: Notify::new(),
            current_bps: AtomicU32::new(bps.map(|v| v.get()).unwrap_or(0)),
        }
    }

    async fn acquire(&self, size: NonZeroU32) -> crate::Result<()> {
        // Flowbit patch: a new limit counts for those already waiting too. With a low one and
        // many peers, the last of them would go on waiting for minutes.
        loop {
            // Before looking at the limiter, so a change in between isn't missed
            let changed = self.changed.notified();
            let Some(rl) = self.limiter.load_full() else {
                return Ok(());
            };
            tokio::select! {
                res = rl.until_n_ready(size) => {
                    res?;
                    return Ok(());
                }
                () = changed => {}
            }
        }
    }

    fn set(&self, limit: Option<NonZeroU32>) {
        let new = Self::new_inner(limit);
        self.limiter.swap(new);
        self.current_bps
            .store(limit.map(|v| v.get()).unwrap_or(0), Ordering::Relaxed);
        self.changed.notify_waiters();
    }

    fn get(&self) -> Option<NonZeroU32> {
        NonZeroU32::new(self.current_bps.load(Ordering::Relaxed))
    }
}

pub struct Limits {
    down: Limit,
    up: Limit,
}

impl Limits {
    pub fn new(config: LimitsConfig) -> Self {
        Self {
            down: Limit::new(config.download_bps),
            up: Limit::new(config.upload_bps),
        }
    }

    pub async fn prepare_for_upload(&self, len: NonZeroU32) -> crate::Result<()> {
        self.up.acquire(len).await
    }

    pub async fn prepare_for_download(&self, len: NonZeroU32) -> crate::Result<()> {
        self.down.acquire(len).await
    }

    pub fn set_upload_bps(&self, bps: Option<NonZeroU32>) {
        self.up.set(bps);
    }

    pub fn set_download_bps(&self, bps: Option<NonZeroU32>) {
        self.down.set(bps);
    }

    // Flowbit patch
    pub fn set_config(&self, config: LimitsConfig) {
        self.set_upload_bps(config.upload_bps);
        self.set_download_bps(config.download_bps);
    }

    pub fn get_upload_bps(&self) -> Option<NonZeroU32> {
        self.up.get()
    }

    pub fn get_download_bps(&self) -> Option<NonZeroU32> {
        self.down.get()
    }

    pub fn get_config(&self) -> LimitsConfig {
        LimitsConfig {
            upload_bps: self.get_upload_bps(),
            download_bps: self.get_download_bps(),
        }
    }
}

// Flowbit patch: one torrent goes first, and the others make room for it
/// A limit that all torrents but one share for downloading. It comes on top of their own
/// limits and the session's.
pub struct Room {
    first: AtomicUsize,
    others: Limit,
}

const NOBODY: usize = usize::MAX;

impl Default for Room {
    fn default() -> Self {
        Self {
            first: AtomicUsize::new(NOBODY),
            others: Limit::new(None),
        }
    }
}

impl Room {
    /// Which torrent goes first, by id, and how much the others may download together
    pub fn set(&self, first: Option<usize>, others: Option<NonZeroU32>) {
        self.first
            .store(first.unwrap_or(NOBODY), Ordering::Relaxed);
        let others = others.filter(|_| first.is_some());
        if others == self.others.get() {
            // Those who wait look again: what they wait for may be watched by now
            self.others.changed.notify_waiters();
        } else {
            self.others.set(others);
        }
    }

    /// Whether a torrent has to leave room for another one
    pub fn is_made_by(&self, id: usize) -> bool {
        self.others.get().is_some() && self.first.load(Ordering::Relaxed) != id
    }

    /// Waits until a torrent may ask for more. What's being watched never waits.
    pub(crate) async fn prepare_for_download(
        &self,
        id: usize,
        is_watched: impl Fn() -> bool,
        len: NonZeroU32,
    ) -> crate::Result<()> {
        loop {
            // Before looking, so a change in between isn't missed
            let changed = self.others.changed.notified();
            if !self.is_made_by(id) || is_watched() {
                return Ok(());
            }
            let Some(limiter) = self.others.limiter.load_full() else {
                return Ok(());
            };
            tokio::select! {
                res = limiter.until_n_ready(len) => {
                    res?;
                    return Ok(());
                }
                () = changed => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    const CHUNK: NonZeroU32 = NonZeroU32::new(CHUNK_SIZE).unwrap();

    fn down(bps: u32) -> LimitsConfig {
        LimitsConfig {
            download_bps: NonZeroU32::new(bps),
            upload_bps: None,
        }
    }

    #[tokio::test]
    async fn a_limit_below_one_chunk_a_second_slows_down() {
        let limits = Limits::new(down(CHUNK_SIZE / 2));
        let start = Instant::now();
        for _ in 0..2 {
            limits.prepare_for_download(CHUNK).await.unwrap();
        }
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(1900), "{took:?}");
        assert!(took < Duration::from_secs(4), "{took:?}");
    }

    #[tokio::test]
    async fn the_first_and_what_is_watched_never_wait() {
        let room = Arc::new(Room::default());
        let soon = |id: usize, watched: bool| {
            let room = room.clone();
            async move {
                let wait = room.prepare_for_download(id, move || watched, CHUNK);
                let wait = tokio::time::timeout(Duration::from_millis(200), wait);
                wait.await.is_ok()
            }
        };
        // Nobody is first
        assert!(soon(1, false).await && soon(1, false).await);
        // One byte a second for the others, after one chunk
        room.set(Some(7), NonZeroU32::new(1));
        assert!(soon(1, false).await);
        assert!(!soon(1, false).await && !soon(2, false).await);
        assert!(soon(7, false).await && soon(7, false).await);
        assert!(soon(1, true).await && soon(1, true).await);
        assert!(room.is_made_by(1) && !room.is_made_by(7));
        // Those who wait go on as soon as nobody is first anymore
        let waiting = {
            let room = room.clone();
            tokio::spawn(async move { room.prepare_for_download(1, || false, CHUNK).await })
        };
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!waiting.is_finished());
        room.set(None, NonZeroU32::new(1));
        let done = tokio::time::timeout(Duration::from_secs(5), waiting).await;
        done.unwrap().unwrap().unwrap();
        assert!(!room.is_made_by(1));
    }

    #[tokio::test]
    async fn a_new_limit_counts_for_those_already_waiting() {
        let limits = Arc::new(Limits::new(down(1)));
        limits.prepare_for_download(CHUNK).await.unwrap();
        // Hours, at one byte a second
        let waiting: Vec<_> = (0..100)
            .map(|_| {
                let limits = limits.clone();
                tokio::spawn(async move { limits.prepare_for_download(CHUNK).await })
            })
            .collect();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(waiting.iter().all(|w| !w.is_finished()));
        limits.set_config(LimitsConfig::default());
        for w in waiting {
            let done = tokio::time::timeout(Duration::from_secs(5), w).await;
            done.unwrap().unwrap().unwrap();
        }
    }
}
