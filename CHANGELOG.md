# Changelog

All notable changes to Flowbit. Versions follow [Semantic Versioning](https://semver.org).

## [0.3.6] - 2027-01-01

### Added

- **One torrent first.** In a torrent's menu, "Download this one first" has the others make room for
  it until it's downloaded. They still get the speed it doesn't use, and what you're watching isn't
  held back.

### Security

- Everything Flowbit connects to was gone through again. The privacy policy now also names the two
  computers it joins the DHT through, and says that people sharing a torrent tell each other who else
  does.
- `zbus`, which connects Flowbit to the desktop on Linux, is updated because of a known vulnerability
  (RUSTSEC-2026-0752). `tokio` and other libraries are updated too.

## [0.3.5] - 2026-12-31

### Security

- **Answers from trackers have limits.** A magnet link or torrent could name a tracker whose answer
  filled the memory, or one that made Flowbit ask it again without pause. We recommend that everyone
  updates.
- At most 200 of a torrent's trackers are used, so a torrent can't make Flowbit flood a server.
- Answers from routers in the local network have limits too.
- On Linux, other accounts on the computer can no longer open Flowbit's data folder.

## [0.3.4] - 2026-12-31

### Added

- **A speed limit for one torrent.** Its menu has "Speed limit…", for downloading and uploading. The
  other torrents keep their speed, and the limit stays until you remove it.

### Fixed

- A speed limit under 16 KB/s stopped downloads or uploads instead of slowing them down.
- Raising or removing a speed limit takes effect right away, also with many people connected.

### Security

- The app checks more of what its window asks for: only files you dropped or picked can be shared or
  translated, and the download folder only changes in its own dialog.
- `zbus` and `zvariant`, which connect Flowbit to the desktop on Linux, are updated because of known
  vulnerabilities (RUSTSEC-2026-0740, RUSTSEC-2026-0741).

## [0.3.3] - 2026-12-29

### Added

- **Enough space first.** A new torrent that doesn't fit on the drive, along with the downloads in
  progress, stays paused instead of filling it. Flowbit says how much space is missing, and you can
  choose fewer files or start it anyway.

### Security

- A torrent is no longer saved over files of yours that have the same names and other sizes. It gets
  a new folder, with a number after its name.

## [0.3.2] - 2026-12-28

### Changed

- The player on Windows, mpv, is now the build of 10 December 2026.

### Security

- Opening magnet links is stricter about what other people send, and uses a limited amount of
  memory.
- `zbus`, which connects Flowbit to the desktop on Linux, is updated because of a known
  vulnerability (RUSTSEC-2026-0724).

## [0.3.1] - 2026-12-26

### Changed

- The torrent engine, librqbit, is now version 9.1.0.
- Arabic counts files, torrents and subtitle lines the way Arabic does, and more of its texts are
  clearer.

### Fixed

- Playing something while Flowbit is still checking its files waits for the check, instead of
  failing.
- Sharing a file works whatever its size is. It failed for some sizes that are common in disk
  images.
- Choosing which files to download could, rarely, make a torrent hang.
- People whose first message arrives in several parts are no longer turned away.

### Security

- All of Flowbit's own safety changes to the engine were gone through again on the new version. New
  tests attack Flowbit in the two ways that 0.3.0 fixed, over a real connection.

## [0.3.0] - 2026-12-25

### Added

- **More speed, if you want it.** Preferences → Speed & network has two new choices: how many
  people each torrent connects to, and how many pieces Flowbit asks each of them for at once.
  Both start at 128, as before.
- A button that restores the default settings.

### Security

Updating is recommended: other people sharing a torrent, or anyone who could reach Flowbit's port,
could make earlier versions close.

- A peer that asks for a part of a torrent's description that doesn't exist is refused.
- Many unfinished connections at once no longer stop Flowbit.
- Settings that could overload the computer or stop downloads are kept within safe limits, also
  when the settings file is edited or damaged.

## [0.2.3] - 2026-12-25

### Changed

- Arabic is rewritten all over Flowbit, in clear and consistent Modern Standard Arabic.

### Security

- The local server that streams to the player takes a limited number of connections at once, and
  tells browsers that other sites may not embed its answers.
- Tighter rules for what Flowbit's window may load.

## [0.2.2] - 2026-12-23

### Changed

- Flowbit asks before it opens magnet links and `.torrent` files, the first time it runs. It took
  them over by itself before.

### Fixed

- Uninstalling on Windows also removes Flowbit's settings for magnet links and `.torrent` files.

## [0.2.1] - 2026-12-23

### Added

- **Updates inside Flowbit.** When a new version is out, Flowbit shows what's new in it and asks
  whether to update. It downloads in the background, checks its signature, and installs it when
  you restart or quit. You can also wait, or skip a version.
- What's new, shown once after an update, and any time from Preferences.
- Preferences: look for new versions now, or turn the daily check off.

### Changed

- Updated libraries, among them Tauri's plugins and `tokio`.

## [0.2.0] - 2026-12-23

### Added

- **Clear messages when something goes wrong.** When a link doesn't work or a download stops,
  Flowbit says what happened and what to do about it, with technical details you can copy. Links
  that can't work are caught in the Add window itself.
- Magnet links show in the list while Flowbit looks for them, and can be cancelled.
- A message when nobody shares a torrent after 3 minutes, or when it only has sources Flowbit
  can't download from.
- Adding a torrent that's already in the list highlights it.
- Info hashes in base32 (32 letters), and download links that redirect to a magnet link.

### Fixed

- Resume works on a torrent that stopped with an error. It did nothing before.

### Security

Please update: a harmful magnet link or `.torrent` file could close 0.1.0.

- Magnet links made to crash the app or use up its memory are refused, and so are torrents with
  impossible sizes.
- Torrents and links can't reach services on your computer through redirects, domain names or
  unusual spellings of 127.0.0.1.
- Updated libraries with known vulnerabilities (`serde_json`, `url`, `cookie`).
- Every file is now built on GitHub from the public code, with a signed proof you can check.

## [0.1.0] - 2026-11-10

Version numbers start over at 0.1.0 with this release. Versions 1.3.0 to 1.4.0 below came before it.

### Added

- **Select all**: tick torrents in the list, or all of them, and remove them together, with or
  without their files.

### Fixed

- Reopening Flowbit no longer repeats the "Download finished" notification for torrents that
  finished earlier.

## 1.4.0 - 2026-11-07

### Added

- **Linux**: `.deb` (Ubuntu, Debian…), `.rpm` (Fedora, openSUSE…) and AppImage packages, built on
  Ubuntu 22.04. Everything works as on Windows, with these differences:
  - Videos play in the system's mpv (the packages install it). Your own mpv settings are kept.
  - Flowbit makes itself the app for magnet links and `.torrent` files with `xdg-mime`.
  - API keys are kept in a file only your account can read, as Linux has no built-in equivalent
    of Windows DPAPI.
  - Dropping `.torrent` files and magnet links works; to share your own files, use **Add torrent
    → Share a folder or a file**.
  - Executable files, `.desktop` launchers and scripts from torrents are shown in their folder
    instead of being opened.

## 1.3.1 - 2026-11-07

### Added

- **Stop when a download finishes** (Preferences → Downloads, on by default): finished torrents
  pause instead of seeding. Press **Start seeding** on a torrent to keep sharing it, and Flowbit
  remembers that choice. Files and folders you share yourself always seed.

### Changed

- Playing a file that's already downloaded no longer restarts the torrent: it plays from disk.
- "Resume all" (window and tray) leaves finished torrents stopped.

### Fixed

- Explorer shows thumbnails for finished videos while the torrent is still in the list. Finished
  files used to stay open for writing, which kept other programs from reading them.

## 1.3.0 - 2026-11-07

First public release.

### Torrents

- librqbit 9.0.1 engine in Rust: magnet links, `.torrent` files and URLs, DHT, UPnP, fast resume
- Stream video and audio in mpv while they download
- Choose which files to download; unchecking every file pauses the torrent and keeps what's on disk
- Share files and folders by dropping them on the window (asks first), or create a `.torrent`
- Download and upload limits, listening port, extra trackers
- Opens magnet links and `.torrent` files for the current user (no admin rights)
- Runs in the tray with only the engine (about 60 MB) when the window is closed

### Watch library

- Continue watching, episodes grouped by show, watched marks, "play next"
- Watch position followed through mpv's IPC pipe; marked watched at 90%
- Posters taken from the video with mpv

### Subtitle translator

- SRT, WebVTT and ASS; timings, styles and positions untouched; saved next to the video
- Engines: Google Translate, DeepL API Free, AI models (Gemini, Groq, OpenRouter, OpenAI, Ollama,
  any OpenAI-compatible server) and LibreTranslate, each with a setup guide in the app
- AI translation with context from earlier lines, Arabic style (MSA, Gulf, Egyptian, Levantine)
  and a glossary of names to keep
- Right-to-left fix and optional bilingual subtitles
- API keys encrypted with Windows DPAPI

### Interface

- English and Arabic (right to left), light and dark themes
- Pages stay centered on wide and maximized windows

### Security

- Safe file paths for torrent contents on Windows (drive prefixes, alternate data streams,
  reserved names)
- Locked-down local streaming server (secret URL, host check, GET/HEAD only)
- Loopback trackers stripped from magnet links
- Programs and scripts from torrents are revealed, not run; other downloads get the Mark of the Web
- The window can only navigate inside the app and only listen to events

[0.3.6]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.6
[0.3.5]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.5
[0.3.4]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.4
[0.3.3]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.3
[0.3.2]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.2
[0.3.1]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.1
[0.3.0]: https://github.com/GENERAL868/flowbit/releases/tag/v0.3.0
[0.2.3]: https://github.com/GENERAL868/flowbit/releases/tag/v0.2.3
[0.2.2]: https://github.com/GENERAL868/flowbit/releases/tag/v0.2.2
[0.2.1]: https://github.com/GENERAL868/flowbit/releases/tag/v0.2.1
[0.2.0]: https://github.com/GENERAL868/flowbit/releases/tag/v0.2.0
[0.1.0]: https://github.com/GENERAL868/flowbit/releases/tag/v0.1.0
