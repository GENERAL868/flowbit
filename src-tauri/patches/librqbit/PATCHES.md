# librqbit 9.0.1, patched for Flowbit

This folder is [librqbit](https://github.com/ikatson/rqbit) 9.0.1 by Igor Katson, as published on
crates.io, under the Apache License 2.0 (see `LICENSE`). Flowbit uses it through
`[patch.crates-io]` in `../../Cargo.toml`.

Changes from the published crate, each marked "Flowbit patch" in the code:

| File | Change |
|---|---|
| `src/safe_path.rs` | New. Turns names from torrent metadata into safe relative paths on Windows: no drive prefixes (`C:evil.exe`), alternate data streams, reserved names (`CON`, `NUL`…), forbidden characters, or trailing dots and spaces. |
| `src/safe_url.rs` | New. Recognizes URLs that name this computer in any spelling (`127.1`, `0x7f000001`…), and an HTTP client that refuses to reach it through a redirect or a domain name. |
| `src/safe_info.rs` | New. Refuses torrents whose sizes make no sense (a piece length of 0, sizes that overflow, the wrong number of pieces) before librqbit calculates with them. Also finds the part of a torrent's description that a peer asks for, used in `src/torrent_state/live/mod.rs`: one past the end stopped the app (fixed in librqbit 9.1.0, #704). |
| `src/lib.rs` | Exports `safe_path`, `safe_url` and `safe_info`. |
| `src/torrent_state/mod.rs` | File paths come from `safe_path::safe_relative_path`. |
| `src/session.rs` | Torrent subfolder names go through `safe_path` too. Trackers on this computer are dropped, from magnet links and .torrent files, and HTTP trackers use the client from `safe_url`. Torrents, from files and from peers, go through `safe_info`. |
| `src/session.rs` | The listener doesn't panic when all places for new connections are taken and one of them fails (fixed in librqbit 9.1.0, #674). |
| `src/storage/filesystem/opened_file.rs` | `mark_file_sparse` was called inside `tracing::debug!()`, so it never ran with debug logging off; it now always runs, and files are sparse on Windows. Also `reopen_read_only()` and `lock_for_write()` (below). |
| `src/storage/mod.rs`, `src/storage/filesystem/fs.rs`, `src/storage/middleware/*.rs` | New `TorrentStorage::on_file_completed()`. The filesystem storage reopens a finished file read-only, and reopens it for writing if it's ever written to again. A read/write handle kept on Windows stops other programs (Explorer's thumbnails, players, antivirus) from opening the file with read-only sharing. |
| `src/session.rs`, `src/torrent_state/mod.rs`, `src/torrent_state/live/mod.rs` | New `SessionOptions::peer_request_window`: how many blocks to ask one peer for at once, instead of a fixed 128. |
| `src/torrent_state/live/mod.rs`, `src/torrent_state/initializing.rs` | Call `on_file_completed()` when a file's last piece is verified, and at startup for files that are already complete. Both places had a comment saying files are reopened read-only, but no code did it. |
