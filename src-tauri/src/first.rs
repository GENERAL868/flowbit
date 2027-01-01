//! One torrent first: while it downloads, the others share what it leaves of the connection.
//! How much that is can't be known, so it's tried out. The others may take more and more
//! until the first one slows down, and then get less again.

use std::num::NonZeroU32;

/// What the others always get, so the people they download from aren't lost
const LEAST: u64 = 64 * 1024;
/// Below this the first torrent isn't really downloading, and nobody has to wait for it
const IDLE: u64 = 16 * 1024;
/// A decision every so many looks, as the speeds are averages of the last 5 seconds: what
/// the decision before did has to show in them
const LOOKS: u32 = 3;

/// How much the others may download together. Speeds are in bytes a second.
#[derive(Debug, Default)]
pub struct Share {
    /// None while nobody has to make room
    limit: Option<u64>,
    /// The first torrent's speed when it goes well. It fades, as the connection can change.
    best: f64,
    /// The limit at which the first one slowed down
    too_much: Option<u64>,
    idle: u32,
    looks: u32,
    first: u64,
    others: u64,
}

impl Share {
    /// Called every two seconds with the speed of the first torrent and of all the others.
    /// Returns the others' new limit.
    pub fn look(&mut self, first: u64, others: u64) -> Option<NonZeroU32> {
        self.first = self.first.saturating_add(first);
        self.others = self.others.saturating_add(others);
        self.looks += 1;
        if self.looks >= LOOKS {
            let looks = u64::from(self.looks);
            let (first, others) = (self.first / looks, self.others / looks);
            (self.first, self.others, self.looks) = (0, 0, 0);
            self.decide(first, others);
        }
        self.limit()
    }

    pub fn limit(&self) -> Option<NonZeroU32> {
        let limit = u32::try_from(self.limit?).unwrap_or(u32::MAX);
        NonZeroU32::new(limit)
    }

    fn decide(&mut self, first: u64, others: u64) {
        if first < IDLE {
            self.idle += 1;
            if self.idle >= 2 {
                self.limit = None;
            }
            return;
        }
        self.idle = 0;
        let Some(limit) = self.limit else {
            self.start();
            return;
        };
        self.best = (self.best * 0.98).max(first as f64);
        if (first as f64) < self.best * 0.9 {
            self.too_much = Some(limit);
            self.limit = Some((limit / 2).max(LEAST));
        } else if others > limit / 10 * 7 {
            // Twice as much, until close to what was too much before
            let careful = self.too_much.map_or(u64::MAX, |l| l / 10 * 8);
            let more = if limit < careful {
                limit.saturating_mul(2).min(careful)
            } else {
                limit + limit / 20
            };
            self.limit = Some(more.min(u64::from(u32::MAX)));
        }
    }

    /// A torrent was put first, or downloads again
    pub fn start(&mut self) {
        *self = Self {
            limit: Some(LEAST),
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1024 * 1024;

    /// Ten minutes on a made-up connection: how fast the first torrent and the others could
    /// go, and the connection for both. Returns their average speeds after the first minute.
    fn ten_minutes(line: u64, first: u64, others: u64) -> (u64, u64) {
        let mut share = Share::default();
        share.start();
        let mut limit = share.limit();
        let mut last = Vec::new();
        for second in 0..600 {
            let others = limit.map_or(others, |l| others.min(l.get().into()));
            // When both want more than there is, both get less
            let squeeze = (line as f64 / (first + others).max(1) as f64).min(1.0);
            let speeds = [first, others].map(|s| (s as f64 * squeeze) as u64);
            last.push(speeds);
            if second % 2 == 0 {
                let recent = &last[last.len().saturating_sub(5)..];
                let average =
                    |i: usize| recent.iter().map(|s| s[i]).sum::<u64>() / recent.len() as u64;
                limit = share.look(average(0), average(1));
            }
        }
        let after = &last[60..];
        let average = |i: usize| after.iter().map(|s| s[i]).sum::<u64>() / after.len() as u64;
        (average(0), average(1))
    }

    #[test]
    fn a_fast_first_torrent_gets_nearly_everything() {
        let (first, _) = ten_minutes(10 * MB, 20 * MB, 20 * MB);
        assert!(first > 9 * MB, "{first}");
        let (first, _) = ten_minutes(MB, 5 * MB, 5 * MB);
        assert!(first > MB / 10 * 9, "{first}");
    }

    #[test]
    fn what_a_slow_first_torrent_leaves_is_used() {
        let (first, others) = ten_minutes(10 * MB, 2 * MB, 20 * MB);
        assert!(first > 2 * MB / 10 * 8, "{first}");
        assert!(others > 5 * MB, "{others}");
    }

    #[test]
    fn nobody_waits_for_a_torrent_that_gets_nothing() {
        let (_, others) = ten_minutes(10 * MB, 0, 20 * MB);
        assert_eq!(others, 10 * MB);
    }

    #[test]
    fn it_starts_over_when_the_first_one_downloads_again() {
        let mut share = Share::default();
        share.start();
        for _ in 0..LOOKS * 2 {
            share.look(0, 0);
        }
        assert_eq!(share.limit(), None);
        for _ in 0..LOOKS {
            share.look(MB, 9 * MB);
        }
        assert_eq!(share.limit(), NonZeroU32::new(LEAST as u32));
    }

    #[test]
    fn any_speed_is_fine() {
        let mut share = Share::default();
        share.start();
        for speed in [0, 1, u64::MAX, u64::MAX / 2, 0, u64::MAX] {
            for _ in 0..100 {
                share.look(speed, u64::MAX - speed);
                share.look(speed, speed);
            }
        }
        assert!(share.limit().is_none_or(|l| u64::from(l.get()) >= LEAST));
    }
}
