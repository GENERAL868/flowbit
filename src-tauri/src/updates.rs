//! Finds new versions on GitHub, shows what's in them, and installs them when the user
//! says so. Every update is signed: one that wasn't made by Flowbit's release workflow,
//! or that belongs to another version than it claims, is refused (see "plugins.updater"
//! in tauri.conf.json). Nothing about the user is sent.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::Context;
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{
    changelog::{self, Release},
    errors::{coded, UserError},
};

const DAY: u64 = 24 * 60 * 60;
/// How long "Later" is
const REMIND_AFTER: u64 = 3 * DAY;

/// Kept in update.json in the data folder
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Saved {
    /// The last version whose news the user has seen
    last_version: Option<Version>,
    skipped: Option<Version>,
    /// Don't ask again before this time (seconds since 1970)
    remind_after: u64,
    /// The last version a notification was shown for
    announced: Option<Version>,
    /// An update was started: the next start finds out whether it worked
    installing: Option<Version>,
    /// Flowbit was going to open again by itself after it
    reopening: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Status {
    Available,
    Downloading,
    /// Downloaded and checked
    Ready,
    Installing,
}

struct Found {
    version: Version,
    releases: Vec<Release>,
    status: Status,
    received: u64,
    total: Option<u64>,
    error: Option<UserError>,
    update: Option<Update>,
    download: Option<tauri::async_runtime::JoinHandle<()>>,
}

/// An update, for the window
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateView {
    version: Version,
    status: Status,
    received: u64,
    total: Option<u64>,
    error: Option<UserError>,
    security: bool,
    /// The user hasn't answered yet
    ask: bool,
    skipped: bool,
    /// Flowbit can install it; otherwise the user downloads it from its page
    can_install: bool,
}

pub struct Updates {
    dir: PathBuf,
    current: Version,
    can_install: bool,
    inner: Mutex<Inner>,
}

struct Inner {
    saved: Saved,
    found: Option<Found>,
    /// What's new since the version used before, until the user has seen it
    news: Vec<Release>,
}

/// How the last start of Flowbit ended up here
#[derive(Debug, Default, PartialEq)]
pub struct Started {
    /// Opened by an update, not by the user
    pub reopened: bool,
    /// An update that was started but didn't happen
    pub failed: Option<Version>,
}

impl Updates {
    /// `returning`: Flowbit was used on this computer before
    pub fn load(
        dir: &Path,
        current: Version,
        can_install: bool,
        returning: bool,
    ) -> (Self, Started) {
        let mut saved: Saved = std::fs::read(dir.join("update.json"))
            .ok()
            .and_then(|json| serde_json::from_slice(&json).ok())
            .unwrap_or_default();
        let installing = saved.installing.take();
        let started = Started {
            reopened: std::mem::take(&mut saved.reopening),
            failed: installing.filter(|v| *v > current),
        };

        let none = Version::new(0, 0, 0);
        let news = match &saved.last_version {
            Some(last) if *last < current => {
                changelog::between(changelog::built_in(), last, &current)
            }
            // From before Flowbit kept track: only this version's news
            None if returning => changelog::between(changelog::built_in(), &none, &current)
                .into_iter()
                .filter(|r| r.version == current)
                .collect(),
            _ => Vec::new(),
        };
        if news.is_empty() {
            saved.last_version = Some(current.clone());
        }

        let updates = Self {
            dir: dir.to_owned(),
            current,
            can_install,
            inner: Mutex::new(Inner {
                saved,
                found: None,
                news,
            }),
        };
        // What an earlier download left behind
        std::fs::remove_file(updates.file()).ok();
        updates.change(|_| ());
        (updates, started)
    }

    fn file(&self) -> PathBuf {
        self.dir.join("update.download")
    }

    /// Changes something and saves it
    fn change<T>(&self, change: impl FnOnce(&mut Inner) -> T) -> T {
        let mut inner = self.inner.lock().unwrap();
        let result = change(&mut inner);
        if let Ok(json) = serde_json::to_vec_pretty(&inner.saved) {
            let tmp = self.dir.join("update.json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                std::fs::rename(&tmp, self.dir.join("update.json")).ok();
            }
        }
        result
    }

    /// Changes the update that was found, without saving
    fn with_found(&self, change: impl FnOnce(&mut Found)) {
        if let Some(found) = &mut self.inner.lock().unwrap().found {
            change(found);
        }
    }

    pub fn view(&self) -> Option<UpdateView> {
        let inner = self.inner.lock().unwrap();
        let found = inner.found.as_ref()?;
        let skipped = inner.saved.skipped.as_ref() == Some(&found.version);
        Some(UpdateView {
            version: found.version.clone(),
            status: found.status,
            received: found.received,
            total: found.total,
            error: found.error.clone(),
            security: found.releases.iter().any(Release::is_security),
            ask: found.status == Status::Available
                && found.error.is_none()
                && !skipped
                && now() >= inner.saved.remind_after,
            skipped,
            can_install: self.can_install,
        })
    }

    /// What's new in the update that was found
    pub fn found_releases(&self) -> Vec<Release> {
        let inner = self.inner.lock().unwrap();
        inner
            .found
            .as_ref()
            .map(|f| f.releases.clone())
            .unwrap_or_default()
    }

    /// What's new since the last version, once
    pub fn news(&self) -> Vec<Release> {
        self.inner.lock().unwrap().news.clone()
    }

    pub fn news_seen(&self) {
        self.change(|inner| {
            inner.news.clear();
            inner.saved.last_version = Some(self.current.clone());
        });
    }

    pub fn later(&self) {
        self.change(|inner| inner.saved.remind_after = now() + REMIND_AFTER);
    }

    pub fn skip(&self) {
        self.change(|inner| {
            inner.saved.skipped = inner.found.as_ref().map(|f| f.version.clone());
        });
    }

    fn busy(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        inner
            .found
            .as_ref()
            .is_some_and(|f| matches!(f.status, Status::Downloading | Status::Installing))
    }

    /// A version is out. The one already found keeps its download.
    fn found(&self, version: Version, releases: Vec<Release>, update: Option<Update>) {
        let mut inner = self.inner.lock().unwrap();
        if inner.found.as_ref().is_some_and(|f| f.version == version) {
            return;
        }
        inner.found = Some(Found {
            version,
            releases,
            status: Status::Available,
            received: 0,
            total: None,
            error: None,
            update,
            download: None,
        });
    }

    /// The version to show a notification for, once
    pub fn to_announce(&self) -> Option<Version> {
        if !self.view()?.ask {
            return None;
        }
        self.change(|inner| {
            let version = inner.found.as_ref()?.version.clone();
            let new = inner.saved.announced.as_ref() != Some(&version);
            inner.saved.announced = Some(version.clone());
            new.then_some(version)
        })
    }

    pub fn is_ready(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        inner
            .found
            .as_ref()
            .is_some_and(|f| f.status == Status::Ready)
    }

    /// The page to download it from by hand
    pub fn page(&self) -> String {
        const RELEASES: &str = "https://github.com/GENERAL868/flowbit/releases";
        let inner = self.inner.lock().unwrap();
        match &inner.found {
            Some(found) => format!("{RELEASES}/tag/v{}", found.version),
            None => format!("{RELEASES}/latest"),
        }
    }

    /// Asks GitHub for the newest version. Returns whether there's an update.
    pub async fn check(&self, app: &AppHandle) -> anyhow::Result<bool> {
        if self.busy() {
            return Ok(true);
        }
        let updater = app
            .updater_builder()
            .timeout(Duration::from_secs(30))
            .configure_client(|client| {
                client
                    .user_agent(concat!("Flowbit ", env!("CARGO_PKG_VERSION")))
                    .connect_timeout(Duration::from_secs(15))
                    .read_timeout(Duration::from_secs(30))
            })
            .build()?;
        let Some(update) = updater
            .check()
            .await
            .map_err(|e| coded("update-check", e.to_string()))?
        else {
            return Ok(false);
        };
        let version = Version::parse(&update.version)?;
        let releases = self.releases_in(&update, &version);
        self.found(version, releases, Some(update));
        Ok(true)
    }

    fn releases_in(&self, update: &Update, version: &Version) -> Vec<Release> {
        let all = update.raw_json.get("releases").cloned();
        let all: Vec<Release> = all
            .and_then(|json| serde_json::from_value(json).ok())
            .unwrap_or_default();
        let releases = changelog::between(all, &self.current, version);
        if !releases.is_empty() {
            return releases;
        }
        vec![Release {
            version: version.clone(),
            date: String::new(),
            en: update.body.clone().unwrap_or_default(),
            ar: String::new(),
        }]
    }

    /// Downloads the update in the background and checks its signature
    pub fn download(&self, app: &AppHandle) {
        let mut inner = self.inner.lock().unwrap();
        let Some(found) = &mut inner.found else {
            return;
        };
        let (Status::Available, Some(update), true) =
            (found.status, found.update.clone(), self.can_install)
        else {
            return;
        };
        found.status = Status::Downloading;
        found.received = 0;
        found.error = None;
        let app = app.clone();
        found.download = Some(tauri::async_runtime::spawn(async move {
            let updates = app.state::<Updates>();
            let result = updates.fetch(&update).await;
            updates.with_found(|found| {
                found.download = None;
                match result {
                    Ok(()) => found.status = Status::Ready,
                    Err(e) => {
                        found.status = Status::Available;
                        found.error = Some(e.into());
                    }
                }
            });
        }));
    }

    async fn fetch(&self, update: &Update) -> anyhow::Result<()> {
        let failed = |e: String| coded("update-download", e);
        let bytes = update
            .download(
                |chunk, total| {
                    self.with_found(|found| {
                        found.received += chunk as u64;
                        found.total = total;
                    });
                },
                || (),
            )
            .await
            .map_err(|e| failed(e.to_string()))?;
        // Kept in a file, not in memory, until it's installed; checked again then
        std::fs::write(self.file(), bytes)
            .context("couldn't save the update")
            .map_err(|e| failed(format!("{e:#}")))
    }

    pub fn cancel_download(&self) {
        self.with_found(|found| {
            if let (Status::Downloading, Some(download)) = (found.status, found.download.take()) {
                download.abort();
                found.status = Status::Available;
            }
        });
        self.later();
    }

    /// Checks the downloaded update again, right before it's installed
    pub fn prepare(&self, mpv: &Path) -> anyhow::Result<(Update, Vec<u8>)> {
        if is_running(mpv) {
            return Err(coded("update-playing", "mpv is open"));
        }
        let update = {
            let inner = self.inner.lock().unwrap();
            let ready = inner.found.as_ref().filter(|f| f.status == Status::Ready);
            ready.and_then(|f| f.update.clone())
        };
        let update = update.context("no update is ready")?;
        let checked = std::fs::read(self.file())
            .map_err(|e| e.to_string())
            .and_then(|bytes| match update.verify(&bytes) {
                Ok(()) => Ok(bytes),
                Err(e) => Err(e.to_string()),
            });
        match checked {
            Ok(bytes) => Ok((update, bytes)),
            Err(e) => {
                // Changed or removed since: it has to be downloaded again
                self.with_found(|found| found.status = Status::Available);
                Err(coded("update-download", e))
            }
        }
    }

    /// Notes that the installation starts, so the next start knows
    pub fn installing(&self, reopen: bool) {
        self.change(|inner| {
            if let Some(found) = &mut inner.found {
                found.status = Status::Installing;
                inner.saved.installing = Some(found.version.clone());
                inner.saved.reopening = reopen;
            }
        });
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether Flowbit was installed in a way it can update itself: with the Windows
/// installer, or as an AppImage. The portable version and .deb/.rpm packages are
/// replaced by the user.
pub fn can_install(app: &AppHandle) -> bool {
    #[cfg(windows)]
    {
        let _ = app;
        std::env::current_exe().is_ok_and(|exe| {
            exe.with_file_name("uninstall.exe").is_file()
                && !exe.with_file_name("Portable Settings").is_dir()
        })
    }
    #[cfg(not(windows))]
    {
        app.env().appimage.is_some()
    }
}

/// The installer can't replace a program that's running. Windows says so when it's
/// opened for writing. Elsewhere the player isn't part of Flowbit.
fn is_running(program: &Path) -> bool {
    cfg!(windows)
        && program.is_file()
        && std::fs::OpenOptions::new()
            .write(true)
            .open(program)
            .is_err_and(|e| matches!(e.raw_os_error(), Some(5 | 32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(version: &str) -> Version {
        Version::parse(version).unwrap()
    }

    /// A folder of its own for each test, removed when it ends
    struct Dir(PathBuf);

    impl Dir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("flowbit-updates-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn start(&self, version: &str, returning: bool) -> (Updates, Started) {
            Updates::load(&self.0, v(version), true, returning)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn asks_until_there_is_an_answer() {
        let dir = Dir::new("ask");
        let (updates, _) = dir.start("0.2.0", true);
        assert!(updates.view().is_none());
        updates.found(v("0.3.0"), Vec::new(), None);
        assert!(updates.view().unwrap().ask);
        assert_eq!(updates.to_announce(), Some(v("0.3.0")));
        assert_eq!(updates.to_announce(), None, "announced twice");

        // Later: it's still there, but doesn't ask, after a restart either
        updates.later();
        assert!(!updates.view().unwrap().ask);
        let (updates, _) = dir.start("0.2.0", true);
        updates.found(v("0.3.0"), Vec::new(), None);
        assert!(!updates.view().unwrap().ask);
        updates.change(|inner| inner.saved.remind_after = now() - 1);
        assert!(updates.view().unwrap().ask);

        // Skipped: only the version after it asks again
        updates.skip();
        let view = updates.view().unwrap();
        assert!(view.skipped && !view.ask);
        updates.found(v("0.4.0"), Vec::new(), None);
        let view = updates.view().unwrap();
        assert!(!view.skipped && view.ask);
    }

    #[test]
    fn news_is_shown_once_and_only_after_an_update() {
        let current = env!("CARGO_PKG_VERSION");
        let dir = Dir::new("fresh");
        let (updates, _) = dir.start(current, false);
        assert!(
            updates.news().is_empty(),
            "a new user has nothing to compare"
        );

        let dir = Dir::new("news");
        let (updates, _) = dir.start(current, true);
        assert_eq!(updates.news().len(), 1);
        // Closed before it was seen: shown the next time
        let (updates, _) = dir.start(current, true);
        assert_eq!(updates.news().len(), 1);
        updates.news_seen();
        let (updates, _) = dir.start(current, true);
        assert!(updates.news().is_empty());
    }

    #[test]
    fn an_update_that_didnt_happen_is_noticed() {
        let dir = Dir::new("failed");
        let (updates, started) = dir.start("0.2.0", true);
        assert_eq!(started, Started::default());
        updates.found(v("0.3.0"), Vec::new(), None);
        updates.installing(true);
        let (_, started) = dir.start("0.2.0", true);
        assert!(started.reopened);
        assert_eq!(started.failed, Some(v("0.3.0")));
        // Only said once
        let (updates, started) = dir.start("0.2.0", true);
        assert_eq!(started, Started::default());

        updates.found(v("0.3.0"), Vec::new(), None);
        updates.installing(false);
        let (_, started) = dir.start("0.3.0", true);
        assert_eq!(started, Started::default());
    }

    #[test]
    fn a_broken_file_is_no_problem() {
        let dir = Dir::new("broken");
        std::fs::write(dir.0.join("update.json"), "{ \"skipped\": 7").unwrap();
        let (updates, started) = dir.start("0.2.0", true);
        assert_eq!(started, Started::default());
        updates.found(v("0.3.0"), Vec::new(), None);
        assert!(updates.view().unwrap().ask);
    }
}
