//! Space on the drives downloads are saved to: how much is free, and which torrents need
//! more than that.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use librqbit::{ManagedTorrent, Session, TorrentStatsState};

/// Keeps new torrents that don't fit from downloading, and knows how much is missing
pub struct Space {
    session: Arc<Session>,
    /// Bytes missing for each stopped torrent that doesn't fit, by id
    missing: Mutex<HashMap<usize, u64>>,
    /// New torrents that were stopped here, until someone starts them
    held: Mutex<HashSet<usize>>,
    /// One at a time: of two that don't fit together, only one is stopped
    checking: tokio::sync::Mutex<()>,
}

impl Space {
    pub fn new(session: Arc<Session>) -> Arc<Self> {
        Arc::new(Self {
            session,
            missing: Mutex::default(),
            held: Mutex::default(),
            checking: tokio::sync::Mutex::default(),
        })
    }

    /// Stops a new torrent if it doesn't fit, as soon as its files are checked: what's
    /// already on the drive doesn't need more space
    pub fn check_new(self: &Arc<Self>, torrent: Arc<ManagedTorrent>) {
        let space = self.clone();
        tokio::spawn(async move {
            // Fails if it's removed meanwhile, or can't be written
            if torrent.wait_until_initialized().await.is_ok() {
                space.hold_if_too_big(&torrent).await;
            }
        });
    }

    async fn hold_if_too_big(self: &Arc<Self>, torrent: &Arc<ManagedTorrent>) {
        let _one = self.checking.lock().await;
        if torrent.is_paused() {
            return;
        }
        let Some(missing) = self.measure(torrent.clone()).await else {
            return;
        };
        let id = torrent.id();
        self.missing.lock().unwrap().insert(id, missing);
        self.held.lock().unwrap().insert(id);
        if self.session.pause(torrent).await.is_err() {
            self.forget(id);
        }
    }

    /// Whether a torrent has the space it needs right now
    pub async fn fits(self: &Arc<Self>, torrent: Arc<ManagedTorrent>) -> bool {
        self.measure(torrent).await.is_none()
    }

    /// Bytes missing for a stopped torrent, as last measured
    pub fn missing(&self, id: usize) -> Option<u64> {
        self.missing.lock().unwrap().get(&id).copied()
    }

    /// Whether Flowbit stopped this torrent itself, and nobody started it since
    pub fn is_held(&self, id: usize) -> bool {
        self.held.lock().unwrap().contains(&id)
    }

    /// Someone started the torrent, or removed it
    pub fn forget(&self, id: usize) {
        self.missing.lock().unwrap().remove(&id);
        self.held.lock().unwrap().remove(&id);
    }

    /// Measures the stopped torrents again and again: space gets used and freed up, and
    /// other files get chosen
    pub async fn keep_measuring(self: Arc<Self>) {
        loop {
            self.measure_stopped().await;
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }

    pub async fn measure_stopped(self: &Arc<Self>) {
        let _one = self.checking.lock().await;
        let space = self.clone();
        let measured = tokio::task::spawn_blocking(move || {
            let stopped = space.torrents(|t| matches!(t.stats().state, TorrentStatsState::Paused));
            stopped
                .iter()
                .filter_map(|t| Some((t.id(), space.missing_for(t)?)))
                .collect::<HashMap<_, _>>()
        });
        if let Ok(missing) = measured.await {
            *self.missing.lock().unwrap() = missing;
        }
    }

    /// On its own thread: a sleeping or network drive takes a while to answer
    async fn measure(self: &Arc<Self>, torrent: Arc<ManagedTorrent>) -> Option<u64> {
        let space = self.clone();
        tokio::task::spawn_blocking(move || space.missing_for(&torrent))
            .await
            .ok()?
    }

    /// How many bytes are missing to finish a torrent and the others that are downloading
    /// to the same drive. None if they fit, or if the drive doesn't say.
    fn missing_for(&self, torrent: &Arc<ManagedTorrent>) -> Option<u64> {
        if torrent.stats().finished {
            return None;
        }
        let free = free_and_total(torrent.output_folder())?.0;
        let drive = drive_of(torrent.output_folder());
        let mut together = self.torrents(|t| {
            t.id() != torrent.id() && matches!(t.stats().state, TorrentStatsState::Live)
        });
        together.retain(|t| drive_of(t.output_folder()) == drive);
        together.push(torrent.clone());

        // Nearly always there's enough, and no file has to be looked at
        let most = together.iter().map(|t| {
            let stats = t.stats();
            stats.total_bytes.saturating_sub(stats.progress_bytes)
        });
        if most.fold(0, u64::saturating_add) <= free {
            return None;
        }
        let needed = together
            .iter()
            .map(|t| left_to_write(t))
            .fold(0, u64::saturating_add);
        needed.checked_sub(free).filter(|missing| *missing > 0)
    }

    /// The unfinished torrents that match
    fn torrents(&self, matches: impl Fn(&ManagedTorrent) -> bool) -> Vec<Arc<ManagedTorrent>> {
        let all: Vec<_> = self
            .session
            .with_torrents(|torrents| torrents.map(|(_, t)| t.clone()).collect());
        all.into_iter()
            .filter(|t| !t.stats().finished && matches(t))
            .collect()
    }
}

/// Space the chosen files of a torrent still need
fn left_to_write(torrent: &ManagedTorrent) -> u64 {
    let progress = torrent.stats().file_progress;
    let chosen: Option<HashSet<usize>> = torrent.only_files().map(|o| o.into_iter().collect());
    torrent
        .with_metadata(|meta| {
            meta.file_infos
                .iter()
                .enumerate()
                .filter(|(i, f)| {
                    !f.attrs.padding && chosen.as_ref().is_none_or(|chosen| chosen.contains(i))
                })
                .map(|(i, f)| {
                    let done = progress.get(i).copied().unwrap_or(0);
                    if done >= f.len {
                        return 0;
                    }
                    let path = torrent.output_folder().join(&f.relative_filename);
                    f.len.saturating_sub(done.max(space_taken(&path)))
                })
                .fold(0, u64::saturating_add)
        })
        .unwrap_or(0)
}

/// The path itself, or its closest parent that exists: the download folder might not yet
fn existing(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.exists())
}

#[cfg(windows)]
mod system {
    use std::{os::windows::ffi::OsStrExt, path::Path};

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            free_to_caller: *mut u64,
            total: *mut u64,
            total_free: *mut u64,
        ) -> i32;
        fn GetVolumePathNameW(path: *const u16, volume: *mut u16, length: u32) -> i32;
        fn GetCompressedFileSizeW(path: *const u16, high: *mut u32) -> u32;
    }

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain(Some(0)).collect()
    }

    pub fn free_and_total(path: &Path) -> Option<(u64, u64)> {
        let path = wide(super::existing(path)?);
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        let ok =
            unsafe { GetDiskFreeSpaceExW(path.as_ptr(), &mut free, &mut total, &mut total_free) };
        (ok != 0).then_some((free, total))
    }

    /// The drive, or the folder a drive is mounted in
    pub fn drive_of(path: &Path) -> Option<Vec<u16>> {
        let path = wide(super::existing(path)?);
        let length = path.len().max(260) + 1;
        let mut volume = vec![0u16; length];
        let ok = unsafe { GetVolumePathNameW(path.as_ptr(), volume.as_mut_ptr(), length as u32) };
        (ok != 0).then_some(volume)
    }

    /// Files are sparse where the drive allows it: they take up what was written. On FAT32
    /// and exFAT they take their full size from the start.
    pub fn space_taken(path: &Path) -> u64 {
        const FAILED: u32 = u32::MAX;
        let path = wide(path);
        let mut high = 0u32;
        match unsafe { GetCompressedFileSizeW(path.as_ptr(), &mut high) } {
            FAILED => 0,
            low => (u64::from(high) << 32) | u64::from(low),
        }
    }
}

#[cfg(unix)]
mod system {
    use std::{
        os::unix::{ffi::OsStrExt, fs::MetadataExt},
        path::Path,
    };

    // statvfs field types differ between platforms (u32 or u64)
    #[allow(clippy::unnecessary_cast)]
    pub fn free_and_total(path: &Path) -> Option<(u64, u64)> {
        let existing = super::existing(path)?;
        let c_path = std::ffi::CString::new(existing.as_os_str().as_bytes()).ok()?;
        let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statvfs(c_path.as_ptr(), &mut st) } != 0 {
            return None;
        }
        let block = st.f_frsize as u64;
        Some((st.f_bavail as u64 * block, st.f_blocks as u64 * block))
    }

    pub fn drive_of(path: &Path) -> Option<u64> {
        Some(super::existing(path)?.metadata().ok()?.dev())
    }

    /// Files are sparse where the drive allows it: they take up what was written
    pub fn space_taken(path: &Path) -> u64 {
        path.metadata().map_or(0, |m| m.blocks() * 512)
    }
}

pub use system::free_and_total;
use system::{drive_of, space_taken};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::TestDir;

    #[test]
    fn sparse_files_take_up_what_was_written() {
        let dir = TestDir::new("sparse");
        let full = dir.0.join("full");
        std::fs::write(&full, vec![1; 1_000_000]).unwrap();
        assert!(space_taken(&full) >= 1_000_000);
        assert_eq!(space_taken(&dir.0.join("missing")), 0);
    }

    #[test]
    fn a_folder_that_doesnt_exist_yet_is_on_its_parents_drive() {
        let dir = TestDir::new("drive");
        let later = dir.0.join("later").join("on");
        assert!(drive_of(&later).is_some());
        assert_eq!(drive_of(&later), drive_of(&dir.0));
        assert!(free_and_total(&later).unwrap().0 > 0);
    }
}
