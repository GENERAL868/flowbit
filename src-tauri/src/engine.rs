use std::{
    collections::HashSet,
    net::Ipv6Addr,
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::Context;
use librqbit::{
    api::TorrentIdOrHash, dht::DhtPersistenceConfig, limits::LimitsConfig, AddTorrent,
    AddTorrentOptions, AddTorrentResponse, ConnectionOptions, CreateTorrentOptions,
    DhtSessionConfig, ListenerMode, ListenerOptions, ManagedTorrent, PeerConnectionOptions,
    Session, SessionOptions, SessionPersistenceConfig, TorrentStatsState,
};
use serde::Serialize;

use crate::{
    errors::{coded, download_error, UserError},
    fetch::{self, Fetched},
    first::Share,
    links::{self, Link, LinkError},
    pending::Pending,
    prefs::{Prefs, MAX_LIMIT},
    space::Space,
    stream_server::StreamServer,
};

/// Port of the local streaming server that mpv plays from. A fixed port, and a
/// secret that's kept between runs, keep stream URLs the same, so mpv remembers
/// where you stopped watching.
const STREAM_PORT: u16 = 52525;

/// Trackers added to new torrents we create
const DEFAULT_TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://tracker.torrent.eu.org:451/announce",
];

/// The torrent engine: a librqbit session, plus an HTTP server on localhost that
/// streams files to the player while they download.
pub struct Engine {
    session: Arc<Session>,
    pub stream: Arc<StreamServer>,
    /// Taken by start_streaming(), once the engine is in an Arc
    stream_listener: Mutex<Option<tokio::net::TcpListener>>,
    /// Links being opened
    pub pending: Pending,
    /// Which torrents don't fit on their drive
    pub space: Arc<Space>,
    /// Info hashes of torrents that only have sources librqbit can't use
    web_only: Mutex<HashSet<String>>,
    /// The torrent the others make room for right now, by id, and how much they may take
    first: Mutex<Option<(usize, Share)>>,
}

/// A torrent that was added, or was already in the list
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Added {
    pub id: usize,
    pub existing: bool,
}

impl Engine {
    pub async fn start(data_dir: &Path, prefs: &Prefs) -> anyhow::Result<Self> {
        let download_dir = PathBuf::from(&prefs.download_dir);
        std::fs::create_dir_all(&download_dir).ok();

        let opts = SessionOptions {
            // Remember torrents between runs, and skip rechecking files that were
            // already verified (fast resume)
            persistence: Some(SessionPersistenceConfig::Json {
                folder: Some(data_dir.join("session")),
            }),
            fastresume: true,
            dht: Some(DhtSessionConfig {
                persistence: Some(DhtPersistenceConfig {
                    dump_interval: None,
                    config_filename: Some(data_dir.join("dht.json")),
                }),
                ..Default::default()
            }),
            // TCP only: uTP is still marked experimental in librqbit
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpOnly,
                listen_addr: (Ipv6Addr::UNSPECIFIED, prefs.listen_port).into(),
                enable_upnp_port_forwarding: true,
                ..Default::default()
            }),
            ratelimits: limits(prefs),
            peer_limit: Some(prefs.connections as usize),
            connect: Some(ConnectionOptions {
                peer_opts: Some(PeerConnectionOptions {
                    max_request_window: Some(prefs.request_window as usize),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            trackers: prefs
                .trackers
                .iter()
                .filter_map(|t| t.parse().ok())
                .collect(),
            client_name_and_version: Some(format!("Flowbit {}", env!("CARGO_PKG_VERSION"))),
            ..Default::default()
        };

        let session = Session::new_with_opts(download_dir, opts)
            .await
            .context("couldn't start the torrent engine")?;
        let (stream, listener) = StreamServer::bind(STREAM_PORT, stream_secret(data_dir))
            .await
            .context("couldn't start the streaming server")?;

        Ok(Self {
            space: Space::new(session.clone()),
            session,
            stream: Arc::new(stream),
            stream_listener: Mutex::new(Some(listener)),
            pending: Pending::default(),
            web_only: Mutex::default(),
            first: Mutex::default(),
        })
    }

    pub fn start_streaming(self: &Arc<Self>) {
        if let Some(listener) = self.stream_listener.lock().unwrap().take() {
            crate::stream_server::spawn(listener, self.stream.clone(), Arc::downgrade(self));
        }
    }

    pub fn session(&self) -> &Arc<Session> {
        &self.session
    }

    pub fn handle(&self, id: usize) -> anyhow::Result<Arc<ManagedTorrent>> {
        self.session()
            .get(TorrentIdOrHash::Id(id))
            .context("torrent not found")
    }

    pub fn set_limits(&self, prefs: &Prefs) {
        self.session().ratelimits.set_config(limits(prefs));
    }

    /// Limits for one torrent, in KB/s, on top of the ones for all of them. 0 is no limit.
    /// The engine saves them with the torrent, and forgets them when it's removed.
    pub async fn set_torrent_limits(
        &self,
        id: usize,
        download: u32,
        upload: u32,
    ) -> anyhow::Result<()> {
        let handle = self.handle(id)?;
        let limits = limits_of(download, upload);
        self.session().set_torrent_limits(&handle, limits).await;
        Ok(())
    }

    /// Has the others make room for a torrent while it downloads, see first.rs. Called every
    /// two seconds with its info hash, which is empty when no torrent goes first.
    pub fn make_room(&self, info_hash: &str, torrents: &[TorrentView]) {
        let mut now = self.first.lock().unwrap();
        let room = &self.session().room;
        let first = torrents
            .iter()
            .find(|t| t.info_hash == info_hash && t.downloads());
        let Some(first) = first else {
            *now = None;
            room.set(None, None);
            return;
        };
        let limit = match now.as_mut() {
            Some((id, share)) if *id == first.id => {
                let others = torrents.iter().filter(|t| t.id != first.id && !t.watched);
                share.look(first.down_speed, others.map(|t| t.down_speed).sum())
            }
            _ => {
                let mut share = Share::default();
                share.start();
                let limit = share.limit();
                *now = Some((first.id, share));
                limit
            }
        };
        room.set(Some(first.id), limit);
    }

    /// Adds a magnet link, info hash, URL or .torrent file path. Links are listed in
    /// `pending` until they're open.
    pub async fn add(&self, source: &str, output_folder: Option<String>) -> anyhow::Result<Added> {
        let link = match links::parse(source) {
            Err(LinkError::NotALink) => {
                let bytes = read_torrent_file(Path::new(source.trim()))?;
                return self.add_file(bytes, output_folder).await;
            }
            link => link?,
        };
        if let Some(added) = self.find(&link) {
            return Ok(added);
        }
        let pending = self.pending.start(&link, source)?;
        pending.run(self.open_link(link, output_folder)).await
    }

    async fn open_link(&self, link: Link, output_folder: Option<String>) -> anyhow::Result<Added> {
        let magnet = match link {
            Link::Magnet(magnet) => magnet,
            Link::Web(url) => match fetch::torrent(url).await? {
                Fetched::File(bytes) => return self.add_file(bytes, output_folder).await,
                Fetched::Magnet(magnet) => match links::parse(&magnet)? {
                    Link::Magnet(magnet) => magnet,
                    Link::Web(_) => return Err(LinkError::BadMagnet.into()),
                },
            },
        };
        self.add_torrent(AddTorrent::from_url(magnet), output_folder)
            .await
    }

    /// The torrent a magnet link is for, if it's in the list
    fn find(&self, link: &Link) -> Option<Added> {
        let Link::Magnet(magnet) = link else {
            return None;
        };
        let hash = librqbit::Magnet::parse(magnet).ok()?.as_id20()?;
        let handle = self.session().get(TorrentIdOrHash::Hash(hash))?;
        Some(Added {
            id: handle.id(),
            existing: true,
        })
    }

    pub async fn add_bytes(&self, bytes: Vec<u8>) -> anyhow::Result<Added> {
        if bytes.len() as u64 > MAX_TORRENT_FILE {
            return Err(coded("too-big", "the file is too big for a .torrent"));
        }
        self.add_file(bytes, None).await
    }

    async fn add_file(
        &self,
        bytes: Vec<u8>,
        output_folder: Option<String>,
    ) -> anyhow::Result<Added> {
        let web_only = check_torrent(&bytes)?;
        let added = self
            .add_torrent(AddTorrent::from_bytes(bytes), output_folder)
            .await?;
        if web_only {
            let hash = self.handle(added.id)?.info_hash().as_string();
            self.web_only.lock().unwrap().insert(hash);
        }
        Ok(added)
    }

    /// Whether a torrent only has sources Flowbit can't use, see links::is_web_only
    pub fn is_web_only(&self, info_hash: &str) -> bool {
        self.web_only.lock().unwrap().contains(info_hash)
    }

    async fn add_torrent(
        &self,
        add: AddTorrent<'_>,
        output_folder: Option<String>,
    ) -> anyhow::Result<Added> {
        self.add_with(
            add,
            AddTorrentOptions {
                output_folder,
                // Resume torrents whose files are already there
                overwrite: true,
                ..Default::default()
            },
        )
        .await
    }

    async fn add_with(
        &self,
        add: AddTorrent<'_>,
        opts: AddTorrentOptions,
    ) -> anyhow::Result<Added> {
        let response = self.session().add_torrent(add, Some(opts)).await?;
        match response {
            AddTorrentResponse::Added(id, handle) => {
                self.space.check_new(handle);
                Ok(Added {
                    id,
                    existing: false,
                })
            }
            AddTorrentResponse::AlreadyManaged(id, _) => Ok(Added { id, existing: true }),
            AddTorrentResponse::ListOnly(_) => anyhow::bail!("torrent wasn't added"),
        }
    }

    /// Creates a torrent from a file or folder and starts seeding it. Returns its magnet link.
    pub async fn create(&self, path: &Path) -> anyhow::Result<(usize, String)> {
        let trackers = DEFAULT_TRACKERS.iter().map(|t| t.to_string()).collect();
        let (result, handle) = self
            .session()
            .create_and_serve_torrent(
                path,
                CreateTorrentOptions {
                    name: None,
                    trackers,
                    piece_length: None,
                },
            )
            .await
            .map_err(|err| anyhow::anyhow!("{err}"))?;
        Ok((handle.id(), result.as_magnet().to_string()))
    }

    pub async fn pause(&self, id: usize) -> anyhow::Result<()> {
        let handle = self.handle(id)?;
        if !handle.is_paused() {
            self.session().pause(&handle).await?;
        }
        Ok(())
    }

    /// Starts a torrent, also one that doesn't fit: whoever asks has seen that it doesn't
    pub async fn resume(&self, id: usize) -> anyhow::Result<()> {
        let handle = self.handle(id)?;
        self.space.forget(id);
        // A torrent that stopped with an error starts over, checking its files first
        let failed = matches!(handle.stats().state, TorrentStatsState::Error);
        if handle.is_paused() || failed {
            self.session().unpause(&handle).await?;
        }
        Ok(())
    }

    /// Whether there's enough space to finish a torrent
    pub async fn fits(&self, id: usize) -> bool {
        match self.handle(id) {
            Ok(handle) => self.space.fits(handle).await,
            Err(_) => true,
        }
    }

    pub async fn delete(&self, id: usize, delete_files: bool) -> anyhow::Result<()> {
        self.space.forget(id);
        self.session()
            .delete(TorrentIdOrHash::Id(id), delete_files)
            .await
    }

    /// With no files chosen there's nothing to download or share, so the torrent
    /// pauses; choosing a file again resumes it. Files on disk are kept either way.
    pub async fn set_files(&self, id: usize, files: Vec<usize>) -> anyhow::Result<()> {
        let handle = self.handle(id)?;
        let was_empty = handle.only_files().is_some_and(|o| o.is_empty());
        let files: HashSet<usize> = files.into_iter().collect();
        self.session().update_only_files(&handle, &files).await?;
        if files.is_empty() {
            self.pause(id).await
        } else if was_empty {
            self.resume(id).await
        } else {
            Ok(())
        }
    }

    /// Makes sure a file is being downloaded, so it can be streamed. A file that's
    /// already complete streams from disk, even with the torrent paused.
    pub async fn include_file(&self, id: usize, file: usize) -> anyhow::Result<()> {
        let complete = self
            .files(id)?
            .iter()
            .any(|f| f.index == file && f.length > 0 && f.progress >= f.length);
        if complete {
            return Ok(());
        }
        let handle = self.handle(id)?;
        if let Some(mut only) = handle.only_files() {
            if !only.contains(&file) {
                only.push(file);
                self.set_files(id, only).await?;
            }
        }
        self.resume(id).await
    }

    pub fn list(&self) -> Vec<TorrentView> {
        let mut torrents: Vec<TorrentView> = self.session().with_torrents(|torrents| {
            torrents
                .map(|(id, handle)| TorrentView::new(id, handle))
                .collect()
        });
        for t in &mut torrents {
            if t.state == "paused" && !t.finished {
                t.missing_bytes = self.space.missing(t.id);
            }
            t.makes_room = t.downloads() && !t.watched && self.session().room.is_made_by(t.id);
        }
        torrents
    }

    pub fn files(&self, id: usize) -> anyhow::Result<Vec<FileView>> {
        let handle = self.handle(id)?;
        let only = handle.only_files();
        let stats = handle.stats();
        // Names are the paths the files are saved to: made safe for Windows, see
        // patches/librqbit/src/safe_path.rs
        handle.with_metadata(|meta| {
            meta.file_infos
                .iter()
                .enumerate()
                .map(|(index, fi)| FileView {
                    index,
                    name: fi.relative_filename.to_string_lossy().into_owned(),
                    length: fi.len,
                    progress: stats.file_progress.get(index).copied().unwrap_or(0),
                    included: only.as_ref().is_none_or(|o| o.contains(&index)),
                    padding: fi.attrs.padding,
                })
                .collect()
        })
    }

    /// Where a file is saved, always inside the torrent's folder
    pub fn file_path(&self, id: usize, file: usize) -> anyhow::Result<PathBuf> {
        let handle = self.handle(id)?;
        let relative = handle.with_metadata(|meta| {
            meta.file_infos
                .get(file)
                .map(|fi| fi.relative_filename.clone())
        })?;
        let relative = relative.context("file not found")?;
        librqbit::safe_path::ensure_relative(&relative)?;
        Ok(handle.output_folder().join(relative))
    }

    pub fn torrent_bytes(&self, id: usize) -> anyhow::Result<Vec<u8>> {
        self.handle(id)?
            .with_metadata(|meta| meta.torrent_bytes.to_vec())
    }

    pub fn stream_url(&self, id: usize, file: usize, name: &str) -> String {
        self.stream.url(id, file, name)
    }

    pub fn listen_port(&self) -> Option<u16> {
        self.session().announce_port()
    }
}

fn limits(prefs: &Prefs) -> LimitsConfig {
    limits_of(prefs.download_limit, prefs.upload_limit)
}

/// From KB/s to what the engine takes
fn limits_of(download: u32, upload: u32) -> LimitsConfig {
    let bytes = |kb: u32| NonZeroU32::new(kb.min(MAX_LIMIT) * 1024);
    LimitsConfig {
        download_bps: bytes(download),
        upload_bps: bytes(upload),
    }
}

/// Largest .torrent file we read (big torrents with many files are a few MB)
pub const MAX_TORRENT_FILE: u64 = 20 * 1024 * 1024;

/// Reads a local .torrent file, and nothing else
pub fn read_torrent_file(path: &Path) -> anyhow::Result<Vec<u8>> {
    let is_torrent = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("torrent"));
    if !is_torrent {
        return Err(LinkError::NotALink.into());
    }
    let unreadable = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => coded("file-missing", e.to_string()),
        _ => anyhow::Error::new(e).context("couldn't read the .torrent file"),
    };
    let meta = std::fs::metadata(path).map_err(unreadable)?;
    if !meta.is_file() {
        return Err(coded("bad-torrent", "not a file"));
    }
    if meta.len() > MAX_TORRENT_FILE {
        return Err(coded("too-big", "the file is too big for a .torrent"));
    }
    std::fs::read(path).map_err(unreadable)
}

/// Says what's wrong with a .torrent file the engine couldn't read. Returns whether it
/// only has sources Flowbit can't use.
fn check_torrent(bytes: &[u8]) -> anyhow::Result<bool> {
    let contains = |text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(64)]);
    let start = start.trim_start_matches('\u{feff}').trim_start();
    if start.starts_with('<') {
        return Err(coded("web-page", "a web page, not a .torrent file"));
    }
    match librqbit::torrent_from_bytes(bytes) {
        Ok(torrent) => {
            let trackers: Vec<String> = torrent
                .iter_announce()
                .map(|t| String::from_utf8_lossy(t.as_ref()).into_owned())
                .collect();
            let web_seeds = contains("8:url-list") || contains("9:httpseeds");
            librqbit::safe_info::validate(torrent.info.data)
                .map_err(|e| coded("bad-torrent", format!("{e:#}")))?;
            Ok(links::only_for_the_web(&trackers, web_seeds))
        }
        Err(_) if contains("12:meta versioni2e") => Err(LinkError::V2Only.into()),
        Err(e) => Err(coded(
            "bad-torrent",
            format!("not a valid .torrent file: {e}"),
        )),
    }
}

/// The streaming server's secret, kept in the data folder so stream URLs stay the same
fn stream_secret(data_dir: &Path) -> String {
    let path = data_dir.join("stream-secret");
    if let Ok(secret) = std::fs::read_to_string(&path) {
        let secret = secret.trim();
        if secret.len() == 32 && secret.chars().all(|c| c.is_ascii_hexdigit()) {
            return secret.to_owned();
        }
    }
    let secret = crate::stream_server::random_secret();
    std::fs::write(&path, &secret).ok();
    secret
}

/// What the torrent list shows for each torrent
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentView {
    pub id: usize,
    pub info_hash: String,
    pub name: Option<String>,
    pub output_folder: String,
    /// "initializing", "live", "paused" or "error"
    pub state: &'static str,
    pub error: Option<UserError>,
    pub finished: bool,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub uploaded_bytes: u64,
    pub down_speed: u64,
    pub up_speed: u64,
    /// The torrent's own limits in KB/s, 0 without one
    pub download_limit: u32,
    pub upload_limit: u32,
    pub eta_secs: Option<u64>,
    pub peers: u32,
    pub file_count: usize,
    pub has_metadata: bool,
    /// How much space is missing to finish a stopped torrent, see space.rs
    pub missing_bytes: Option<u64>,
    /// Something is playing from it
    #[serde(skip)]
    pub watched: bool,
    /// It's slower for now, so the first torrent is faster
    pub makes_room: bool,
    /// Filled in by the app: the others make room for this one
    pub first: bool,
    /// Filled in by the app (posters live in its data folder)
    pub has_poster: bool,
}

impl TorrentView {
    fn new(id: usize, handle: &Arc<ManagedTorrent>) -> Self {
        let stats = handle.stats();
        let state = match stats.state {
            TorrentStatsState::Initializing { .. } => "initializing",
            TorrentStatsState::Live => "live",
            TorrentStatsState::Paused => "paused",
            TorrentStatsState::Error => "error",
        };
        let (down_speed, up_speed, eta_secs, peers) = match &stats.live {
            Some(live) => (
                live.download_speed.as_bytes(),
                live.upload_speed.as_bytes(),
                eta(
                    stats.total_bytes.saturating_sub(stats.progress_bytes),
                    live.download_speed.as_bytes(),
                ),
                live.snapshot.peer_stats.live,
            ),
            None => (0, 0, None, 0),
        };
        let limits = handle.shared().ratelimits.get_config();
        let kb = |bytes: Option<NonZeroU32>| bytes.map_or(0, |b| b.get() / 1024);
        let metadata = handle.metadata.load();
        // librqbit counts only the chosen files: with none chosen it would say
        // finished with nothing to show, so count every file instead
        let (mut finished, mut progress_bytes, mut total_bytes) =
            (stats.finished, stats.progress_bytes, stats.total_bytes);
        if let (Some(meta), true) = (
            metadata.as_ref(),
            handle.only_files().is_some_and(|o| o.is_empty()),
        ) {
            total_bytes = meta
                .file_infos
                .iter()
                .filter(|fi| !fi.attrs.padding)
                .map(|fi| fi.len)
                .sum();
            progress_bytes = meta
                .file_infos
                .iter()
                .zip(&stats.file_progress)
                .filter(|(fi, _)| !fi.attrs.padding)
                .map(|(fi, p)| (*p).min(fi.len))
                .sum();
            finished = progress_bytes >= total_bytes;
        }
        Self {
            id,
            info_hash: handle.info_hash().as_string(),
            name: handle.name(),
            output_folder: handle.output_folder().to_string_lossy().into_owned(),
            state,
            error: stats.error.as_deref().map(download_error),
            finished,
            progress_bytes,
            total_bytes,
            uploaded_bytes: stats.uploaded_bytes,
            down_speed,
            up_speed,
            download_limit: kb(limits.download_bps),
            upload_limit: kb(limits.upload_bps),
            eta_secs,
            peers,
            file_count: metadata
                .as_ref()
                .map(|m| {
                    m.info
                        .iter_file_details()
                        .filter(|f| !f.attrs().padding)
                        .count()
                })
                .unwrap_or(0),
            has_metadata: metadata.is_some(),
            missing_bytes: None,
            watched: handle.live().is_some_and(|live| live.is_watched()),
            makes_room: false,
            first: false,
            has_poster: false,
        }
    }

    fn downloads(&self) -> bool {
        self.state == "live" && !self.finished
    }
}

fn eta(remaining: u64, speed: u64) -> Option<u64> {
    (speed > 0 && remaining > 0).then(|| remaining / speed)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub index: usize,
    pub name: String,
    pub length: u64,
    pub progress: u64,
    pub included: bool,
    pub padding: bool,
}

/// A folder for one test, deleted afterwards
#[cfg(test)]
pub struct TestDir(pub PathBuf);

#[cfg(test)]
impl TestDir {
    pub fn new(name: &str) -> Self {
        let id = crate::stream_server::random_secret();
        let dir = std::env::temp_dir().join(format!("flowbit-test-{name}-{id}"));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

#[cfg(test)]
impl Drop for TestDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

#[cfg(test)]
impl Engine {
    /// An engine that doesn't touch the network: no DHT, trackers or incoming peers
    pub async fn offline(download_dir: &Path) -> Self {
        Self::for_tests(download_dir, None, false).await
    }

    async fn for_tests(
        download_dir: &Path,
        listen: Option<ListenerOptions>,
        trackers: bool,
    ) -> Self {
        let session = Session::new_with_opts(
            download_dir.to_owned(),
            SessionOptions {
                dht: None,
                listen,
                disable_trackers: !trackers,
                disable_local_service_discovery: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let (stream, _) = StreamServer::bind(0, "unused".into()).await.unwrap();
        Self {
            space: Space::new(session.clone()),
            session,
            stream: Arc::new(stream),
            stream_listener: Mutex::new(None),
            pending: Pending::default(),
            web_only: Mutex::default(),
            first: Mutex::default(),
        }
    }

    /// Shares a file without announcing it, and waits until it can be streamed
    pub async fn share_quietly(&self, path: &Path) -> usize {
        let (_, handle) = self
            .session
            .create_and_serve_torrent(
                path,
                CreateTorrentOptions {
                    name: None,
                    trackers: Vec::new(),
                    piece_length: None,
                },
            )
            .await
            .unwrap();
        handle.wait_until_initialized().await.unwrap();
        handle.id()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        net::{Ipv4Addr, SocketAddr},
        sync::atomic::{AtomicBool, Ordering},
        time::Duration,
    };

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    use super::*;

    /// A .torrent file whose name and file paths can be anything
    fn torrent(name: &str, files: &[&[&str]]) -> Vec<u8> {
        let text = |s: &str| format!("{}:{s}", s.len());
        let files: String = files
            .iter()
            .map(|path| {
                let path: String = path.iter().map(|part| text(part)).collect();
                format!("d6:lengthi1e4:pathl{path}ee")
            })
            .collect();
        let mut out = format!(
            "d4:infod5:filesl{files}e4:name{}12:piece lengthi16384e6:pieces20:",
            text(name)
        )
        .into_bytes();
        out.extend_from_slice(&[0; 20]);
        out.extend_from_slice(b"ee");
        out
    }

    /// Another person sharing a torrent, who sends whatever they like
    struct Peer(TcpStream);

    impl Peer {
        async fn connect(addr: SocketAddr, info_hash: [u8; 20]) -> std::io::Result<Self> {
            let mut socket = TcpStream::connect(addr).await?;
            let mut hello = b"\x13BitTorrent protocol\0\0\0\0\0\x10\0\0".to_vec();
            hello.extend_from_slice(&info_hash);
            hello.extend_from_slice(b"-XX0000-an-attacker!");
            socket.write_all(&hello).await?;
            socket.read_exact(&mut [0; 68]).await?;
            Ok(Self(socket))
        }

        /// Sends an extension message (BEP 10)
        async fn send(&mut self, id: u8, body: &str) {
            let mut message = (body.len() as u32 + 2).to_be_bytes().to_vec();
            message.extend_from_slice(&[20, id]);
            message.extend_from_slice(body.as_bytes());
            self.0.write_all(&message).await.unwrap();
        }

        /// The next message, or None once Flowbit hangs up
        async fn receive(&mut self) -> Option<Vec<u8>> {
            let len = self.0.read_u32().await.ok()?;
            let mut message = vec![0; len as usize];
            self.0.read_exact(&mut message).await.ok()?;
            Some(message)
        }
    }

    /// An engine that shares one file and takes a few connections at once from this computer
    async fn sharing(dir: &TestDir) -> (Engine, SocketAddr, [u8; 20]) {
        let listen = ListenerOptions {
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            max_pending_incoming_handshake_checks: PLACES,
            ..Default::default()
        };
        let engine = Engine::for_tests(&dir.0, Some(listen), false).await;
        let file = dir.0.join("shared.mkv");
        std::fs::write(&file, "shared").unwrap();
        let id = engine.share_quietly(&file).await;
        let info_hash = engine.handle(id).unwrap().info_hash().0;
        let addr = engine.session.listen_addr().unwrap();
        (engine, addr, info_hash)
    }

    const PLACES: usize = 8;
    const PATIENCE: Duration = Duration::from_secs(20);

    static PANICKED: AtomicBool = AtomicBool::new(false);

    /// Sets PANICKED when anything panics from now on, in any thread
    fn watch_for_panics() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let print = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                PANICKED.store(true, Ordering::SeqCst);
                print(info);
            }));
        });
    }

    // Before 0.3.0 this closed the app: a panic anywhere does, outside the tests
    #[tokio::test(flavor = "multi_thread")]
    async fn asking_for_a_missing_part_of_the_description_is_refused() {
        watch_for_panics();
        let dir = TestDir::new("description");
        let (_engine, addr, info_hash) = sharing(&dir).await;
        let attack = async {
            let mut peer = Peer::connect(addr, info_hash).await.unwrap();
            peer.send(0, "d1:md11:ut_metadatai2eee").await;
            // The first part exists: Flowbit sends it
            peer.send(3, "d8:msg_typei0e5:piecei0ee").await;
            while !peer.receive().await.unwrap().starts_with(&[20, 2]) {}
            // The one after the end doesn't: Flowbit hangs up
            peer.send(3, "d8:msg_typei0e5:piecei1ee").await;
            while peer.receive().await.is_some() {}
        };
        tokio::time::timeout(PATIENCE, attack).await.unwrap();
        assert!(!PANICKED.load(Ordering::SeqCst));
    }

    /// Opens a magnet link that only these peers know about
    fn open_magnet(engine: &Arc<Engine>, peers: Vec<SocketAddr>) {
        let engine = engine.clone();
        tokio::spawn(async move {
            let magnet = format!("magnet:?xt=urn:btih:{}", "b".repeat(40));
            let opts = AddTorrentOptions {
                initial_peers: Some(peers),
                ..Default::default()
            };
            engine.add_with(AddTorrent::from_url(magnet), opts).await
        });
    }

    /// Waits for Flowbit to connect, and answers it
    async fn accept(listener: &TcpListener) -> Peer {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut hello = [0; 68];
        socket.read_exact(&mut hello).await.unwrap();
        hello[48..].copy_from_slice(b"-XX0000-an-attacker!");
        socket.write_all(&hello).await.unwrap();
        Peer(socket)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_description_has_to_be_asked_for() {
        watch_for_panics();
        let dir = TestDir::new("unasked");
        let engine = Arc::new(Engine::offline(&dir.0).await);
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        open_magnet(&engine, vec![listener.local_addr().unwrap()]);
        let answer = async {
            let mut peer = accept(&listener).await;
            peer.send(3, "d8:msg_typei1e5:piecei0e10:total_sizei4eedata")
                .await;
            while peer.receive().await.is_some() {}
        };
        tokio::time::timeout(PATIENCE, answer).await.unwrap();
        assert!(!PANICKED.load(Ordering::SeqCst));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_some_peers_send_a_big_description_at_once() {
        let dir = TestDir::new("big");
        let engine = Arc::new(Engine::offline(&dir.0).await);
        let mut listeners = Vec::new();
        for _ in 0..10 {
            listeners.push(TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap());
        }
        let addrs = listeners.iter().map(|l| l.local_addr().unwrap()).collect();
        open_magnet(&engine, addrs);
        let answers = async {
            let (mut peers, mut asked) = (Vec::new(), 0);
            for listener in &listeners {
                let mut peer = accept(listener).await;
                peer.send(0, "d1:md11:ut_metadatai2ee13:metadata_sizei33554432ee")
                    .await;
                // Flowbit asks for it, or hangs up
                while let Some(message) = peer.receive().await {
                    if message.starts_with(&[20, 2]) {
                        asked += 1;
                        break;
                    }
                }
                peers.push(peer);
            }
            asked
        };
        let asked = tokio::time::timeout(PATIENCE, answers).await.unwrap();
        assert_eq!(asked, 8);
    }

    /// This computer's address in its network: trackers on 127.0.0.1 are refused
    async fn own_address() -> std::net::IpAddr {
        let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await.unwrap();
        socket.connect("192.0.2.1:9").await.unwrap(); // sends nothing
        socket.local_addr().unwrap().ip()
    }

    /// Opens a magnet link with these trackers
    fn open_with_trackers(engine: &Arc<Engine>, trackers: impl Iterator<Item = String>) {
        let mut magnet = format!("magnet:?xt=urn:btih:{}", "c".repeat(40));
        for tracker in trackers {
            magnet += &format!("&tr={tracker}");
        }
        let engine = engine.clone();
        tokio::spawn(async move {
            let opts = AddTorrentOptions::default();
            engine.add_with(AddTorrent::from_url(magnet), opts).await
        });
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_endless_answer_from_a_tracker_is_cut_off() {
        const MB: usize = 1024 * 1024;
        let dir = TestDir::new("endless");
        let engine = Arc::new(Engine::for_tests(&dir.0, None, true).await);
        let listener = TcpListener::bind((own_address().await, 0)).await.unwrap();
        let tracker = format!("http://{}/announce", listener.local_addr().unwrap());
        open_with_trackers(&engine, [tracker].into_iter());
        let answer = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            socket.read_exact(&mut [0; 100]).await.unwrap();
            socket.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
            let mut sent = 0;
            while sent < 200 * MB && socket.write_all(&[b'x'; 65536]).await.is_ok() {
                sent += 65536;
            }
            sent
        };
        // What the system keeps on its way counts as sent too
        let sent = tokio::time::timeout(PATIENCE, answer).await.unwrap();
        assert!(sent < 50 * MB, "it took {} MB", sent / MB);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_torrent_cant_flood_a_server() {
        let dir = TestDir::new("flood");
        let engine = Arc::new(Engine::for_tests(&dir.0, None, true).await);
        let server = tokio::net::UdpSocket::bind((own_address().await, 0));
        let server = server.await.unwrap();
        let addr = server.local_addr().unwrap();
        open_with_trackers(&engine, (0..2000).map(|i| format!("udp://{addr}/{i}")));
        let mut packets = 0;
        // Until nothing comes for a while
        let quiet = Duration::from_secs(3);
        while let Ok(Ok(_)) = tokio::time::timeout(quiet, server.recv_from(&mut [0; 64])).await {
            packets += 1;
        }
        assert!((1..=200).contains(&packets), "{packets} packets");
    }

    // Before 0.3.0 this closed the app too
    #[tokio::test(flavor = "multi_thread")]
    async fn unfinished_connections_dont_stop_new_ones() {
        let dir = TestDir::new("unfinished");
        let (_engine, addr, info_hash) = sharing(&dir).await;
        let mut silent = Vec::new();
        for _ in 0..PLACES {
            silent.push(TcpStream::connect(addr).await.unwrap());
        }
        // Once every place is taken, one of them gives up
        tokio::time::sleep(Duration::from_millis(500)).await;
        silent.pop();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let peer = tokio::time::timeout(PATIENCE, Peer::connect(addr, info_hash)).await;
        assert!(peer.unwrap().is_ok());
    }

    const HOSTILE: &[&str] = &[
        "..",
        ".",
        "...",
        "../../evil.exe",
        r"..\..\evil.exe",
        "/etc/passwd",
        r"\Windows\evil.dll",
        r"\\server\share\evil.exe",
        r"\\?\C:\evil.exe",
        "C:evil.exe",
        "C:",
        "file.txt:stream",
        "CON",
        "com1.txt",
        "NUL .txt",
        "evil.exe. . ",
        "a\0b",
        "a\nb",
        "",
        " ",
        "\u{202e}gpj.exe",
    ];

    #[tokio::test(flavor = "multi_thread")]
    async fn hostile_names_stay_in_the_download_folder() {
        let dir = TestDir::new("names");
        let downloads = dir.0.join("downloads");
        let engine = Engine::offline(&downloads).await;
        let mut added = 0;
        for (i, evil) in HOSTILE.iter().enumerate() {
            // A different size of padding name keeps the info hashes apart
            let ok = format!("ok{i}");
            for (name, files) in [
                (*evil, [&[ok.as_str()][..], &["b"]]),
                (ok.as_str(), [&[*evil][..], &["b"]]),
                (ok.as_str(), [&["a", *evil, "c"][..], &["b"]]),
            ] {
                let add = AddTorrent::from_bytes(torrent(name, &files));
                let opts = AddTorrentOptions {
                    paused: true,
                    overwrite: true,
                    ..Default::default()
                };
                // Refusing the torrent is fine too
                let Ok(Added { id, .. }) = engine.add_with(add, opts).await else {
                    continue;
                };
                added += 1;
                for file in 0..2 {
                    let path = engine.file_path(id, file).unwrap();
                    let relative = path.strip_prefix(&downloads).expect("outside the folder");
                    librqbit::safe_path::ensure_relative(relative).unwrap();
                    let relative = relative.to_string_lossy();
                    assert!(!relative.contains([':', '\0', '\n']), "{relative:?}");
                }
            }
        }
        assert!(added > HOSTILE.len(), "only {added} were added");
        // Nothing appeared next to the download folder
        let outside: Vec<_> = std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "downloads")
            .collect();
        assert!(outside.is_empty(), "{outside:?}");
    }

    // Found by fuzzing: a piece length of 0 stopped the whole app
    #[tokio::test(flavor = "multi_thread")]
    async fn torrents_with_impossible_sizes_are_refused() {
        let dir = TestDir::new("sizes");
        let engine = Engine::offline(&dir.0).await;
        let good = String::from_utf8(torrent("show", &[&["a"], &["b"]])).unwrap();
        for (from, to) in [
            ("12:piece lengthi16384e", "12:piece lengthi0e"),
            ("12:piece lengthi16384e", "12:piece lengthi1e"),
            ("d6:lengthi1e4", "d6:lengthi18446744073709551615e4"),
            ("d6:lengthi1e4", "d6:lengthi9223372036854775808e4"),
            ("d6:lengthi1e4", "d6:lengthi0e4"),
            ("d6:lengthi1e4", "d6:lengthi70368744177664e4"),
        ] {
            let bad = good.replace(from, to);
            assert_ne!(bad, good);
            let Err(e) = engine.add_bytes(bad.into_bytes()).await else {
                panic!("{to} was accepted")
            };
            assert_eq!(UserError::from(e).code, "bad-torrent", "{to}");
        }
        assert!(engine.add_bytes(good.into_bytes()).await.is_ok());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn links_to_this_computer_are_refused() {
        let dir = TestDir::new("links");
        let engine = Engine::offline(&dir.0).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        for host in ["127.0.0.1", "localhost", "127.1", "[::1]"] {
            let link = format!("http://{host}:{port}/a.torrent");
            let err = engine.add(&link, None).await.unwrap_err();
            assert_eq!(err.downcast_ref(), Some(&LinkError::ThisComputer), "{link}");
        }
        let nobody = tokio::time::timeout(std::time::Duration::from_millis(200), listener.accept());
        assert!(nobody.await.is_err(), "something connected");
    }

    #[test]
    fn only_torrent_files_are_read() {
        let dir = TestDir::new("files");
        let secret = dir.0.join("secret.txt");
        std::fs::write(&secret, "secret").unwrap();
        assert!(read_torrent_file(&secret).is_err());
        assert!(read_torrent_file(&dir.0).is_err());
        let huge = dir.0.join("huge.torrent");
        let file = std::fs::File::create(&huge).unwrap();
        file.set_len(MAX_TORRENT_FILE + 1).unwrap();
        assert!(read_torrent_file(&huge).is_err());
    }

    fn code<T: std::fmt::Debug>(result: anyhow::Result<T>) -> &'static str {
        UserError::from(result.unwrap_err()).code
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn files_that_cant_be_added_say_why() {
        let dir = TestDir::new("bad");
        let engine = Engine::offline(&dir.0).await;
        let v2 = b"d4:infod9:file treede12:meta versioni2e4:name1:a12:piece lengthi16384eee";
        for (bytes, expected) in [
            (&b"<!doctype html><html>"[..], "web-page"),
            (b"\xef\xbb\xbf\r\n <html>", "web-page"),
            (b"", "bad-torrent"),
            (b"d4:info", "bad-torrent"),
            (b"not a torrent", "bad-torrent"),
            (v2, "v2-only"),
        ] {
            assert_eq!(code(engine.add_bytes(bytes.to_vec()).await), expected);
        }
        let huge = vec![0; MAX_TORRENT_FILE as usize + 1];
        assert_eq!(code(engine.add_bytes(huge).await), "too-big");
        let missing = dir.0.join("missing.torrent");
        let missing = missing.to_string_lossy();
        assert_eq!(code(engine.add(&missing, None).await), "file-missing");
        assert_eq!(code(engine.add("hello", None).await), "not-a-link");
        assert!(engine.list().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_torrent_already_in_the_list_is_found() {
        let dir = TestDir::new("twice");
        let engine = Engine::offline(&dir.0).await;
        let bytes = torrent("show", &[&["a.mkv"], &["b.mkv"]]);
        let first = engine.add_bytes(bytes.clone()).await.unwrap();
        assert!(!first.existing);
        let again = engine.add_bytes(bytes).await.unwrap();
        assert!(again.existing && again.id == first.id);
        let hash = engine.handle(first.id).unwrap().info_hash().as_string();
        let magnet = format!("magnet:?xt=urn:btih:{hash}&dn=other");
        let again = engine.add(&magnet, None).await.unwrap();
        assert!(again.existing && again.id == first.id);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_magnet_nobody_answers_is_listed_and_can_be_cancelled() {
        let dir = TestDir::new("pending");
        // A peer that never says anything
        let engine = Arc::new(Engine::offline(&dir.0).await);
        let silent = Link::Magnet(format!("magnet:?xt=urn:btih:{}&dn=Show", "a".repeat(40)));
        let task = {
            let (engine, silent) = (engine.clone(), silent.clone());
            tokio::spawn(async move {
                let pending = engine.pending.start(&silent, "").unwrap();
                pending
                    .run(std::future::pending::<anyhow::Result<()>>())
                    .await
            })
        };
        while engine.pending.list().is_empty() {
            tokio::task::yield_now().await;
        }
        let listed = engine.pending.list();
        assert_eq!((listed.len(), listed[0].name.as_str()), (1, "Show"));
        let again = format!("magnet:?xt=urn:btih:{}", "A".repeat(40));
        assert_eq!(code(engine.add(&again, None).await), "already-adding");
        engine.pending.cancel(listed[0].id);
        assert_eq!(code(task.await.unwrap()), "cancelled");
        assert!(engine.pending.list().is_empty());
    }

    const GIB: u64 = 1 << 30;

    /// A .torrent file with files of these sizes, and pieces of 1 GiB that nothing matches
    fn torrent_of(name: &str, files: &[(&str, u64)]) -> Vec<u8> {
        let list: String = files
            .iter()
            .map(|(file, size)| format!("d6:lengthi{size}e4:pathl{}:{file}ee", file.len()))
            .collect();
        let total: u64 = files.iter().map(|(_, size)| size).sum();
        let hashes = total.div_ceil(GIB) as usize * 20;
        let mut out = format!(
            "d4:infod5:filesl{list}e4:name{}:{name}12:piece lengthi{GIB}e6:pieces{hashes}:",
            name.len()
        )
        .into_bytes();
        out.resize(out.len() + hashes, 7);
        out.extend_from_slice(b"ee");
        out
    }

    /// Waits until the torrent's files are checked, and what follows is done
    async fn settled(engine: &Engine, id: usize) -> TorrentView {
        let handle = engine.handle(id).unwrap();
        let ready = tokio::time::timeout(PATIENCE, handle.wait_until_initialized());
        ready.await.unwrap().unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
        engine.list().into_iter().find(|t| t.id == id).unwrap()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_torrent_that_doesnt_fit_waits() {
        let dir = TestDir::new("space");
        let engine = Engine::offline(&dir.0).await;
        let (free, _) = crate::space::free_and_total(&dir.0).unwrap();
        let huge = free.next_multiple_of(GIB) + 100 * GIB;
        let bytes = torrent_of("huge", &[("small", 10), ("large", huge)]);
        let id = engine.add_bytes(bytes).await.unwrap().id;
        let t = settled(&engine, id).await;
        assert_eq!(t.state, "paused");
        let missing = t.missing_bytes.unwrap();
        assert!((99 * GIB..=102 * GIB).contains(&missing), "{missing}");
        assert!(engine.space.is_held(id));
        assert!(!engine.fits(id).await);

        // Started anyway: it isn't stopped again
        engine.resume(id).await.unwrap();
        let t = settled(&engine, id).await;
        assert_eq!((t.state, t.missing_bytes), ("live", None));
        assert!(!engine.space.is_held(id));

        // The next one has to fit next to it
        let bytes = torrent_of("other", &[("a", 10), ("b", 10)]);
        let other = engine.add_bytes(bytes).await.unwrap().id;
        let t = settled(&engine, other).await;
        assert_eq!(t.state, "paused");
        assert!(t.missing_bytes.is_some());

        // Without the large file there's enough for both
        engine.pause(id).await.unwrap();
        engine.set_files(id, vec![0]).await.unwrap();
        engine.space.measure_stopped().await;
        assert!(engine.list().iter().all(|t| t.missing_bytes.is_none()));
        assert!(engine.fits(id).await && engine.fits(other).await);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_torrent_that_fits_starts() {
        let dir = TestDir::new("fits");
        let engine = Engine::offline(&dir.0).await;
        let bytes = torrent_of("show", &[("a", 10), ("b", 10)]);
        let id = engine.add_bytes(bytes).await.unwrap().id;
        let t = settled(&engine, id).await;
        assert_eq!((t.state, t.missing_bytes), ("live", None));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn files_that_were_there_are_not_written_over() {
        let dir = TestDir::new("mine");
        let engine = Engine::offline(&dir.0).await;
        let single = |length: usize| {
            let start = format!("d4:infod6:lengthi{length}e4:name10:report.pdf");
            let mut bytes = format!("{start}12:piece lengthi16384e6:pieces20:").into_bytes();
            bytes.extend_from_slice(&[7; 20]);
            bytes.extend_from_slice(b"ee");
            bytes
        };
        let mine = dir.0.join("report.pdf");
        std::fs::write(&mine, "my own report").unwrap();
        std::fs::create_dir(dir.0.join("photos")).unwrap();
        let photo = dir.0.join("photos").join("a");
        std::fs::write(&photo, "my own photo").unwrap();

        let photos = torrent_of("photos", &[("a", 500), ("b", 10)]);
        // Both shorter and longer than what's there
        for (bytes, folder) in [
            (single(5), "report (2)"),
            (single(500), "report (3)"),
            (photos, "photos (2)"),
        ] {
            let id = engine.add_bytes(bytes).await.unwrap().id;
            let t = settled(&engine, id).await;
            assert_eq!(Path::new(&t.output_folder), dir.0.join(folder));
            engine.delete(id, true).await.unwrap();
            // Taken, for the next one
            std::fs::create_dir_all(dir.0.join(folder)).unwrap();
            std::fs::write(dir.0.join(folder).join("report.pdf"), "also mine").unwrap();
        }
        assert_eq!(std::fs::read(&mine).unwrap(), b"my own report");
        assert_eq!(std::fs::read(&photo).unwrap(), b"my own photo");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_torrent_added_again_goes_on_in_its_folder() {
        let dir = TestDir::new("again");
        let engine = Engine::offline(&dir.0).await;
        let bytes = torrent_of("show", &[("a", 500), ("b", 10)]);
        for _ in 0..2 {
            let id = engine.add_bytes(bytes.clone()).await.unwrap().id;
            let t = settled(&engine, id).await;
            assert_eq!(Path::new(&t.output_folder), dir.0.join("show"));
            engine.delete(id, false).await.unwrap();
        }
        let file = dir.0.join("show").join("a");
        assert_eq!(std::fs::metadata(file).unwrap().len(), 500);
    }

    /// Shares a file of this many KB from this computer. Returns its .torrent file too.
    async fn seeder(dir: &TestDir, kb: usize) -> (Engine, SocketAddr, Vec<u8>) {
        let listen = ListenerOptions {
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            ..Default::default()
        };
        let engine = Engine::for_tests(&dir.0, Some(listen), false).await;
        let file = dir.0.join("shared.mkv");
        let data: Vec<u8> = (0..kb * 1024).map(|i| (i / 1000) as u8).collect();
        std::fs::write(&file, data).unwrap();
        let id = engine.share_quietly(&file).await;
        let addr = engine.session.listen_addr().unwrap();
        let bytes = engine.torrent_bytes(id).unwrap();
        (engine, addr, bytes)
    }

    /// Starts downloading from the seeder, with a limit in KB/s
    async fn download_from(engine: &Engine, addr: SocketAddr, bytes: Vec<u8>, limit: u32) -> usize {
        let opts = AddTorrentOptions {
            initial_peers: Some(vec![addr]),
            overwrite: true,
            ratelimits: limits_of(limit, 0),
            ..Default::default()
        };
        let add = AddTorrent::from_bytes(bytes);
        engine.add_with(add, opts).await.unwrap().id
    }

    async fn finished(engine: &Engine, id: usize) {
        while !engine.list().iter().any(|t| t.id == id && t.finished) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    // Before 0.3.4 a limit under 16 KB/s stopped the download
    #[tokio::test(flavor = "multi_thread")]
    async fn a_low_limit_slows_a_torrent_down() {
        let (from, to) = (TestDir::new("seeder"), TestDir::new("limited"));
        let (_seeder, addr, bytes) = seeder(&from, 48).await;
        let engine = Engine::offline(&to.0).await;
        let start = std::time::Instant::now();
        let id = download_from(&engine, addr, bytes, 8).await;
        let done = tokio::time::timeout(PATIENCE, finished(&engine, id)).await;
        assert!(done.is_ok(), "it stopped");
        // The first 16 KB come at once, the other 32 at 8 KB/s
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(3500), "{took:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_low_upload_limit_slows_a_torrent_down() {
        let (from, to) = (TestDir::new("slow-seeder"), TestDir::new("fast"));
        let (seeder, addr, bytes) = seeder(&from, 48).await;
        let shared = seeder.list()[0].id;
        seeder.set_torrent_limits(shared, 0, 8).await.unwrap();
        let engine = Engine::offline(&to.0).await;
        let start = std::time::Instant::now();
        let id = download_from(&engine, addr, bytes, 0).await;
        let done = tokio::time::timeout(PATIENCE, finished(&engine, id)).await;
        assert!(done.is_ok(), "it stopped");
        let took = start.elapsed();
        assert!(took >= Duration::from_millis(3500), "{took:?}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_limit_can_be_removed_while_downloading() {
        let (from, to) = (TestDir::new("seeder2"), TestDir::new("unlimited"));
        let (_seeder, addr, bytes) = seeder(&from, 1024).await;
        let engine = Engine::offline(&to.0).await;
        // 17 minutes at this speed
        let id = download_from(&engine, addr, bytes, 1).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let t = &engine.list()[0];
        assert!(!t.finished && t.download_limit == 1, "{}", t.progress_bytes);
        engine.set_torrent_limits(id, 0, 0).await.unwrap();
        let done = tokio::time::timeout(PATIENCE, finished(&engine, id)).await;
        assert!(done.is_ok(), "still slow");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn limits_stay_with_their_torrent() {
        let dir = TestDir::new("limits");
        let prefs = Prefs {
            download_dir: dir.0.join("downloads").to_string_lossy().into_owned(),
            ..Prefs::default()
        };
        let shown = |engine: &Engine| -> Vec<(u32, u32)> {
            let mut torrents = engine.list();
            torrents.sort_by_key(|t| t.id);
            let limits = torrents.iter().map(|t| (t.download_limit, t.upload_limit));
            limits.collect()
        };
        let open = || async {
            Session::new_with_opts(
                PathBuf::from(&prefs.download_dir),
                SessionOptions {
                    dht: None,
                    disable_trackers: true,
                    disable_local_service_discovery: true,
                    persistence: Some(SessionPersistenceConfig::Json {
                        folder: Some(dir.0.join("session")),
                    }),
                    ..Default::default()
                },
            )
            .await
            .unwrap()
        };
        let mut engine = Engine::offline(&dir.0).await;
        engine.session = open().await;
        for name in ["one", "two"] {
            let bytes = torrent_of(name, &[("a", 10), ("b", 10)]);
            let id = engine.add_bytes(bytes).await.unwrap().id;
            settled(&engine, id).await;
        }
        assert_eq!(shown(&engine), [(0, 0), (0, 0)]);
        let first = engine.list().iter().map(|t| t.id).min().unwrap();
        engine.set_torrent_limits(first, 500, 20).await.unwrap();
        assert_eq!(shown(&engine), [(500, 20), (0, 0)]);
        engine.pause(first).await.unwrap();
        engine.resume(first).await.unwrap();
        assert_eq!(shown(&engine), [(500, 20), (0, 0)]);

        // Flowbit starts again
        engine.session.stop().await;
        engine.session = open().await;
        assert_eq!(shown(&engine), [(500, 20), (0, 0)]);

        // Numbers from the window can be anything
        engine.set_torrent_limits(first, u32::MAX, 0).await.unwrap();
        assert_eq!(shown(&engine), [(MAX_LIMIT, 0), (0, 0)]);
        assert!(engine.set_torrent_limits(99, 1, 1).await.is_err());
    }

    /// Waits for something to become true
    async fn until(what: &str, mut done: impl FnMut() -> bool) {
        let wait = async {
            while !done() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        let waited = tokio::time::timeout(PATIENCE, wait).await;
        assert!(waited.is_ok(), "waited too long: {what}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_others_make_room_for_the_first_torrent() {
        const MB: u64 = 1024 * 1024;
        let (from, to) = (TestDir::new("first-from"), TestDir::new("first-to"));
        let listen = ListenerOptions {
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            ..Default::default()
        };
        let sharer = Engine::for_tests(&from.0, Some(listen), false).await;
        let addr = sharer.session.listen_addr().unwrap();
        let engine = Engine::offline(&to.0).await;
        let mut ids = Vec::new();
        for name in ["first.bin", "other.bin"] {
            let file = from.0.join(name);
            std::fs::write(&file, name.repeat(2 * 1024 * 1024)).unwrap();
            let shared = sharer.share_quietly(&file).await;
            let opts = AddTorrentOptions {
                initial_peers: Some(vec![addr]),
                paused: true,
                ..Default::default()
            };
            let bytes = sharer.torrent_bytes(shared).unwrap();
            let added = engine.add_with(AddTorrent::from_bytes(bytes), opts).await;
            ids.push(added.unwrap().id);
        }
        let view = |id: usize| engine.list().into_iter().find(|t| t.id == id).unwrap();
        let (first, other) = (ids[0], ids[1]);
        for id in &ids {
            let handle = engine.handle(*id).unwrap();
            handle.wait_until_initialized().await.unwrap();
        }
        let hash = view(first).info_hash;
        // Some seconds for the first one. The other one could be done in less than one.
        engine.set_torrent_limits(first, 4096, 0).await.unwrap();
        engine.resume(first).await.unwrap();
        until("the first one starts", || view(first).state == "live").await;
        engine.make_room(&hash, &engine.list());
        engine.resume(other).await.unwrap();
        until("the other one starts", || view(other).makes_room).await;
        assert!(!view(first).makes_room);
        until("the first one is done", || view(first).finished).await;
        let meanwhile = view(other).progress_bytes;
        assert!(meanwhile < 2 * MB, "the other one got {meanwhile}");

        // Then it's over, and the other one goes on
        engine.make_room(&hash, &engine.list());
        assert!(!view(other).makes_room);
        until("the other one is done", || view(other).finished).await;
    }

    // The engine gave these one piece too many, or too few
    #[tokio::test(flavor = "multi_thread")]
    async fn files_that_end_where_a_piece_does_can_be_shared() {
        let dir = TestDir::new("exact");
        let engine = Engine::offline(&dir.0).await;
        let image = dir.0.join("disk.iso");
        std::fs::write(&image, vec![1; 4 * 1024 * 1024]).unwrap();
        engine.share_quietly(&image).await;
        let folder = dir.0.join("folder");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), "text").unwrap();
        std::fs::write(folder.join("z.txt"), "").unwrap();
        engine.share_quietly(&folder).await;
        assert_eq!(engine.list().len(), 2);
    }

    #[test]
    fn torrents_made_for_the_web() {
        let with = |extra: &str| {
            let mut bytes = format!("d{extra}").into_bytes();
            bytes.extend_from_slice(&torrent("a", &[&["b"]])[1..]);
            check_torrent(&bytes).unwrap()
        };
        assert!(!with(""));
        assert!(with("8:announce15:wss://a.example"));
        assert!(!with("8:announce18:udp://a.example:80"));
    }
}
