use arc_swap::ArcSwapOption;
use governor::DefaultDirectRateLimiter as RateLimiter;
use governor::Quota;
use serde::Deserialize;
use serde::Serialize;
use std::num::NonZeroU32;
use std::sync::Arc;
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
        use std::sync::atomic::Ordering;
        let new = Self::new_inner(limit);
        self.limiter.swap(new);
        self.current_bps
            .store(limit.map(|v| v.get()).unwrap_or(0), Ordering::Relaxed);
        self.changed.notify_waiters();
    }

    fn get(&self) -> Option<NonZeroU32> {
        use std::sync::atomic::Ordering;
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
