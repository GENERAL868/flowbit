# Development

How the code is laid out, how to build Flowbit, and notes on how it works. To contribute, see also [CONTRIBUTING.md](../CONTRIBUTING.md).

## Layout

```
ui/                    the window: index.html, app.js, updates.js, i18n.js (English, Arabic), style.css, app.css, fonts, sounds
src-tauri/src/
  lib.rs               app setup, commands for the window, tray, notifications, single instance
  engine.rs            librqbit session, torrent and file views, safe file paths
  first.rs             one torrent first: how much the others may download meanwhile
  links.rs             magnet links, info hashes and web links, cleaned before use
  fetch.rs             downloads .torrent files from web links
  errors.rs            what went wrong, as codes the window has a clear text for
  problems.rs          problems the window still has to show, each one once
  pending.rs           links being opened, which can be cancelled
  stream_server.rs     the localhost streaming server mpv plays from
  http.rs              reads the requests it gets
  player.rs            starts mpv on a stream URL
  library.rs           watch library (library.json), following playback through mpv's IPC pipe
  posters.rs           posters grabbed with mpv, and the Mark of the Web
  subtitles.rs         SRT/WebVTT/ASS parsing and writing, timings untouched
  translate.rs         translation engines
  keys.rs              API keys (DPAPI on Windows, a private file on Linux)
  updates.rs           finds, checks and installs new versions of Flowbit
  update_cmds.rs       commands for that, and the daily look for a new version
  changelog.rs         what's new in each version, from the changelogs
  media_cmds.rs        commands for the library, posters and the subtitle translator
  i18n.rs              tray, notification and dialog texts in English and Arabic
  drop.rs              files dropped on the window (paths through WebView2, Windows)
  prefs.rs             preferences (prefs.json)
  handlers.rs          registers magnet links and .torrent files (Windows registry)
  handlers_linux.rs    the same on Linux (desktop entry + xdg-mime)
src-tauri/resources/   mpv's config, .torrent file icon (and mpv.exe, see below)
src-tauri/installer-hooks.nsh   what uninstalling on Windows cleans up
src-tauri/tauri.linux.conf.json   Linux packages: deb, rpm, AppImage
src-tauri/fuzz/         fuzz targets for everything that reads input from outside
src-tauri/patches/     librqbit 9.1.0 and two of its libraries, with fixes (see patches/librqbit/PATCHES.md)
```

## Building

### Linux

On Ubuntu or Debian, [`.github/scripts/linux-deps.sh`](../.github/scripts/linux-deps.sh) installs what's needed (WebKitGTK 4.1, the tray library…). Then, with [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 20 or later:

```bash
npm install
npx tauri build        # .deb, .rpm and .AppImage in src-tauri/target/release/bundle
```

Running needs `mpv` (and `xdg-utils`, for magnet links). Releases are built on Ubuntu 22.04 (glibc 2.35, WebKitGTK 4.1).

### Windows

You need Windows 10 or 11 with:

- [Rust](https://rustup.rs) (stable, `x86_64-pc-windows-msvc`) and the MSVC build tools
- [Node.js](https://nodejs.org) 20 or later
- `mpv.exe`: it's over GitHub's 100 MB file limit, so it isn't in the repository. Download a Windows x86_64 build from [shinchiro/mpv-winbuild-cmake](https://github.com/shinchiro/mpv-winbuild-cmake/releases) (Flowbit ships release 20261210) and put `mpv.exe` in `src-tauri/resources/mpv/`.

```powershell
npm install
npx tauri build        # installer in src-tauri/target/release/bundle/nsis
```

For a portable copy, put `Flowbit.exe` and the `resources` folder from `src-tauri/target/release` in a folder with an empty `Portable Settings` folder next to `Flowbit.exe`.

## Releasing

GitHub builds every file people download, with [`release.yml`](../.github/workflows/release.yml):

1. In a pull request, set the new version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` and their lock files, and describe it in `CHANGELOG.md` and `CHANGELOG.ar.md`, with the same points: Flowbit shows them to people who update.
2. Merge it. The workflow builds the Windows and Linux files, starts them, signs the updates and an attestation for each file, and makes a draft release. Its text is [`release-notes.md`](../.github/release-notes.md), filled from both changelogs. To see it before: `node .github/scripts/release-notes.mjs 0.3.5`. A draft for the version that's already there keeps its author and text, and only gets the files.
3. Look at the draft and publish it. That also creates the tag, and people who have Flowbit are asked to update within a day.

To try the build without a release, run the workflow by hand on another branch. A new mpv needs its address and hashes changed in the workflow.

### Versions and tags

Versions are `major.minor.patch`, and each has one tag, `v0.3.5`, on the commit it was built from. The second number goes up when a [stage of the roadmap](https://github.com/GENERAL868/flowbit/issues/80) begins, the third for every release in it, and 1.0.0 is the end of the roadmap. Publishing the draft makes the tag. Tags are never moved or deleted: attestations and the checksums on the website are about them.

### Updates and their key

Flowbit reads `latest.json` from the newest release. It has the version, what's new, and the addresses and signatures of the installer and the AppImage. The portable version and the `.deb` and `.rpm` packages only get a link to the download page.

Updates are signed with a key of their own, apart from the attestations:

- The public key is `plugins.updater.pubkey` in `tauri.conf.json`. Flowbit only installs files signed with its private key, for the version they claim to be, so an old release can't be passed off as a new one.
- The private key and its password are secrets of the `release` environment on GitHub (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), which only `main` can use.
- **Keep a copy of both somewhere safe.** GitHub never shows them again, and without them nobody who has Flowbit can be updated from inside it anymore.

## Website

[The website](https://general868.github.io/flowbit/) is in `site/`: `layout.html` is what every page has, and `home.html`, `changes.html` and `get.html` are the pages. `text.mjs` has the texts in both languages, the changelogs are the list of changes, and `build.mjs` puts it all together. To look at it, with file sizes and the file check:

```bash
gh api repos/GENERAL868/flowbit/releases > releases.json
node site/build.mjs releases.json
python -m http.server -d site/dist
```

Each download has its own page, such as [`get/deb/`](https://general868.github.io/flowbit/get/deb/), which starts it and says what to do next. Link to those: they're always about the newest version.

[`website.yml`](../.github/workflows/website.yml) publishes it when `site/` changes on `main`, and after each release, so the download links are for the newest one. `site/images` has the library and translator screenshots without the sidebar, 1368 × 1000: make them again when those in `docs/screenshots` change.

## Tests against hostile input

`cargo test` includes attacks on the streaming server, links and torrent file names. The code that reads input from outside is also fuzzed, by [`fuzz.yml`](../.github/workflows/fuzz.yml). To run a target yourself, on Linux:

```bash
cargo install cargo-fuzz
cd src-tauri
mkdir -p fuzz/corpus/links
cargo +nightly fuzz run links fuzz/corpus/links fuzz/seeds/links
```

The targets are `links`, `request`, `subtitles` and `torrent`.

## Notes

- **Stack:** librqbit 9.1.0 for torrents; Tauri 2 on the system's webview (WebView2 on Windows, WebKitGTK on Linux); mpv for playback, bundled on Windows and the system's on Linux; plain JavaScript in `ui/`, with no build step.
- **Data:** `%LOCALAPPDATA%\app.flowbit.desktop` on Windows, `~/.local/share/app.flowbit.desktop` on Linux (prefs, session, DHT, library, webview data). A `Portable Settings` folder next to `Flowbit.exe` makes it portable. `FLOWBIT_DATA_DIR` overrides both, for tests.
- **Streaming:** a small server (`src/stream_server.rs`) on `127.0.0.1:52525` (or a random port if taken). The fixed port and a secret kept in `stream-secret` keep stream URLs stable, so mpv remembers where you stopped watching.
- **TCP only:** librqbit marks uTP as experimental.
- **Not supported by librqbit:** web seeds (BEP 19) and WebRTC peers, so torrents that only have HTTP sources or only browser peers won't download.
- **Drag and drop:** Tauri's drop handling is off (`dragDropEnabled: false`), because the window under the cursor belongs to WebView2's browser process, where it can't register. WebView2 takes the drop, the page sends the files with `chrome.webview.postMessageWithAdditionalObjects`, and `src/drop.rs` reads their paths.
