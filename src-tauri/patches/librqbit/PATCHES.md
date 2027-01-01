# librqbit 9.1.0, patched for Flowbit

This folder is [librqbit](https://github.com/ikatson/rqbit) 9.1.0 by Igor Katson, as published on
crates.io, under the Apache License 2.0 (see `LICENSE`). Flowbit uses it through
`[patch.crates-io]` in `../../Cargo.toml`.

Changes from the published crate, each marked "Flowbit patch" in the code:

| File | Change |
|---|---|
| `src/safe_path.rs` | New. Turns names from torrent metadata into safe relative paths on Windows: no drive prefixes (`C:evil.exe`), alternate data streams, reserved names (`CON`, `NUL`…), forbidden characters, or trailing dots and spaces. `folder_for()` picks another folder for a new torrent when files of something else have its names. |
| `src/safe_url.rs` | New. Recognizes URLs that name this computer in any spelling (`127.1`, `0x7f000001`…), and an HTTP client that refuses to reach it through a redirect or a domain name. |
| `src/safe_info.rs` | New. Refuses torrents whose sizes make no sense (a piece length of 0, sizes that overflow, the wrong number of pieces) before librqbit calculates with them. |
| `src/lib.rs` | Exports `safe_path`, `safe_url` and `safe_info`. |
| `src/torrent_state/mod.rs` | File paths come from `safe_path::safe_relative_path`. |
| `src/session.rs` | Torrent subfolder names go through `safe_path` too, and a new torrent isn't saved over files that aren't its own. Trackers on this computer are dropped, from magnet links and .torrent files, and HTTP trackers use the client from `safe_url`. Torrents, from files and from peers, go through `safe_info`. |
| `src/peer_info_reader/mod.rs` | While a magnet link is being opened: metadata is only taken from a peer after its extended handshake, a repeated handshake doesn't start it over, and at most 8 peers at a time may send metadata over 1 MB. |
| `src/create_torrent_file.rs` | New torrents have the right number of pieces when the files end exactly where a piece does, and when the last file is empty. |
| `src/storage/filesystem/opened_file.rs` | `reopen_read_only()` and `lock_for_write()` (below). |
| `src/storage/mod.rs`, `src/storage/filesystem/fs.rs`, `src/storage/middleware/*.rs` | New `TorrentStorage::on_file_completed()`. The filesystem storage reopens a finished file read-only, and reopens it for writing if it's ever written to again. A read/write handle kept on Windows stops other programs (Explorer's thumbnails, players, antivirus) from opening the file with read-only sharing. |
| `src/torrent_state/live/mod.rs`, `src/torrent_state/initializing.rs` | Call `on_file_completed()` when a file's last piece is verified, and at startup for files that are already complete. Both places had a comment saying files are reopened read-only, but no code did it. |
| `src/torrent_state/live/mod.rs` | `max_request_window` above 128 is only used with a peer once its extended handshake says it accepts that many. Peers drop the requests beyond what they accept. |
| `src/limits.rs`, `src/torrent_state/mod.rs`, `src/torrent_state/live/mod.rs`, `src/session.rs`, `src/session_persistence/*.rs` | A torrent's own speed limits can be changed at any time with `Session::set_torrent_limits()`, stay when it's paused, and are saved with it. Limits under 16 KB/s slow a torrent down instead of failing, and a new limit also counts for those already waiting for the old one. |
| `src/limits.rs`, `src/torrent_state/live/mod.rs`, `src/session.rs` | `Session::room`: one torrent goes first, and the others share a limit for downloading. What's being watched never waits. |
| `src/session.rs` | At most 200 of a torrent's trackers are used (`MAX_TRACKERS`). |
| `../librqbit-tracker-comms` | librqbit-tracker-comms 9.1.0, with limits on what trackers send: 512 KB for an HTTP answer, once unpacked, and 60 s to give it. No tracker is asked more than once a minute. |
| `../librqbit-upnp` | librqbit-upnp 9.1.0, with limits on what routers send: 256 KB for an answer and 10 s to give it, 16 descriptions at once, and 64 addresses to ask for a port. |

Moving to a new version: merge it with the old published version as the common ancestor (`git merge`),
then go through this list. Dropped with 9.1.0, which has them too: the checks behind rqbit #674 and
#704, marking files sparse whatever the log level (#681), and the request window setting (#687).
