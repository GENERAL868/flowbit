# Security policy

## Supported versions

Only the latest release gets security fixes.

## Reporting a vulnerability

Please report it privately through GitHub:
[Security → Report a vulnerability](https://github.com/GENERAL868/flowbit/security/advisories/new).
Don't open a public issue.

Include what an attacker can do, the steps or a sample torrent / magnet link / web page that shows
it, and the versions of Flowbit and of your system. You'll get an answer within a week, and credit in the
release notes if you want it.

## Scope

Flowbit handles untrusted input from torrents, magnet links, trackers, peers and websites. These
are especially interesting:

- Torrent file names that escape the download folder or write alternate data streams
- Websites reaching the local streaming server on `127.0.0.1`
- Requests to local services through trackers or URLs (SSRF)
- Running programs from torrents without the user choosing to
- HTML or script injection into the window through torrent or file names
- Leaking translation API keys

Bugs in librqbit itself that aren't specific to Flowbit can also go to
[rqbit](https://github.com/ikatson/rqbit), and mpv bugs to [mpv](https://github.com/mpv-player/mpv).

## What's already protected

What a malicious torrent, magnet link or website could do, and what stops it:

| Risk | Fix |
|---|---|
| A file named `C:evil.exe` in a torrent: on Windows `PathBuf::push` replaces the whole path, so a torrent could write, or on removal delete, files anywhere | `patches/librqbit/src/safe_path.rs`: every name is made a plain file name (no `:`, `<>"\|?*`, control characters, trailing dots/spaces, `CON`/`NUL`/`COM1`…), and paths must be relative. Also blocks alternate data streams (`file:stream`) |
| A torrent named like files you already have, which would be written over, or deleted along with it | When the sizes of the files that are there don't match the torrent, it gets its own folder, with a number after the name. A file with the same name and the same size is taken for the torrent's own |
| Websites reaching the localhost streaming server: probing or embedding your files, DNS rebinding | The server only streams, needs a 128-bit secret in the URL, accepts only `Host: 127.0.0.1`/`localhost`, GET/HEAD only, 8 KB of headers within 10 s, and a limited number of connections. Other sites may not embed its answers |
| A magnet link with `tr=http://127.0.0.1:…` trackers making the app send requests to local services (SSRF) | Trackers on this computer are removed from magnet links and `.torrent` files, in every spelling (`127.1`, `0x7f000001`…). HTTP trackers and `.torrent` links can't reach it through a redirect or a domain name either |
| Clicking a `.exe`, `.bat`, `.lnk`, `.ps1`… (on Linux an executable, `.desktop` or `.sh` file) from a torrent runs it | Programs and scripts are shown in their folder instead of being opened; on Windows other downloads get the Mark of the Web |
| A magnet link made to crash the app or use up its memory | Magnet links are rebuilt from the parts Flowbit knows, with a valid info hash and a limited file list, before the engine sees them |
| Someone sharing the same torrent, or reaching Flowbit's port, who sends requests or connections made to stop the app | Requests for data that doesn't exist are refused, and connections that never finish only take their own place (`patches/librqbit/PATCHES.md`) |
| A torrent or magnet link that names a tracker made to fill the memory or keep the app busy, or names one server thousands of times to flood it | A tracker's answer may have 512 KB, unpacked, and take a minute. Trackers are asked at most once a minute, and at most 200 for each torrent. Routers in the local network have limits too (`patches/librqbit-tracker-comms`, `patches/librqbit-upnp`) |
| A broken torrent, from a file or from the peers of a magnet link, that stops the app | Sizes are checked before the engine calculates with them (`patches/librqbit/src/safe_info.rs`) |
| Dropping a file by mistake shares it publicly at once | Sharing dropped files and folders asks first |
| Pasted text or the `add` command reading any local file | Only magnet links, http(s) links, info hashes, and `.torrent` files up to 20 MB |
| A fake or changed update, or an old version with a known hole offered as a new one | Updates come over HTTPS and are signed for their exact version; the signature is checked after the download and again before installing. Nothing is installed without asking |
| Something in the window asking the app for more than you did | Only files and folders you dropped or picked can be shared or translated, the download folder only changes in its own dialog, and numbers are kept in a safe range (`src-tauri/src/chosen.rs`, `prefs.rs`) |
| Torrent and file names in the window (HTML injection) | Everything from torrents is escaped; the CSP allows no inline scripts; the window may only listen to events and only navigate inside the app |
| API keys for translation services | Encrypted with Windows DPAPI for your account (on Linux, a file with mode 0600), sent only to their own service over HTTPS, never sent back to the window |

## What's checked automatically

- **The code:** CodeQL (Rust, JavaScript and the workflows) on pull requests that change the app,
  and every week.
- **Libraries:** `cargo deny` checks them against the [RustSec](https://rustsec.org) database on
  pull requests and every day, and opens an issue when it finds something. Dependabot sends the fixes.
- **The build itself:** actions are pinned to a commit, and zizmor checks the workflows.
- **Releases:** built on GitHub from the public code, never on someone's computer. mpv for Windows
  is downloaded from its builder and checked against a known hash. Every file has a signed
  attestation: `gh attestation verify <file> --repo GENERAL868/flowbit`. The website can also
  [compare a file](https://general868.github.io/flowbit/#check) with every one we've published.
- **The project:** [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/GENERAL868/flowbit),
  every week.

Two known advisories can't be fixed yet, because the fixed versions don't fit the libraries that
use them. Neither can happen in Flowbit:

- `ringbuf` 0.4.8 (RUSTSEC-2026-0293), through librqbit's uTP code, needs an element whose `Drop`
  panics. uTP only stores bytes, and uTP is off here.
- `glib` 0.18 (GHSA-wrw7-89jp-8q8g), through Tauri's GTK 3 window on Linux, is about
  `VariantStrIter`, which Flowbit doesn't use.
