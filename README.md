<p align="center">
  <img src="assets/icon.png" width="104" height="104" alt="Flowbit logo">
</p>

<h1 align="center">Flowbit</h1>

<p align="center">
  <strong>Watch torrents while they download.</strong><br>
  A free, open-source torrent client for Windows and Linux,<br>
  with a watch library and a subtitle translator built in.<br>
  No ads, no account, nothing to pay.
</p>

<p align="center">
  <a href="https://general868.github.io/flowbit/get/windows/"><img src="assets/download-windows.svg" height="48" alt="Download for Windows"></a>
  &nbsp;
  <a href="#download"><img src="assets/download-linux.svg" height="48" alt="Download for Linux"></a>
</p>

<p align="center">
  <sub>Windows 10 and 11, 64-bit · <a href="https://general868.github.io/flowbit/get/portable/">Portable version</a> · <a href="#questions">Windows shows a warning?</a></sub>
</p>

<p align="center">
  <a href="https://github.com/GENERAL868/flowbit/releases/latest"><img src="https://img.shields.io/github/v/release/GENERAL868/flowbit?label=release&cacheSeconds=600&style=flat-square&labelColor=1F2630&color=2A9D6E" alt="Latest release"></a>
  <a href="https://github.com/GENERAL868/flowbit/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/GENERAL868/flowbit/ci.yml?event=pull_request&label=tests&style=flat-square&labelColor=1F2630" alt="Tests"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/GENERAL868/flowbit"><img src="https://img.shields.io/ossf-scorecard/github.com/GENERAL868/flowbit?label=openssf%20scorecard&style=flat-square&labelColor=1F2630" alt="OpenSSF Scorecard"></a>
  <a href="#download"><img src="https://img.shields.io/badge/systems-Windows%20%7C%20Linux-2A9D6E?style=flat-square&labelColor=1F2630&color=2A9D6E" alt="Windows and Linux"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2A9D6E?style=flat-square&labelColor=1F2630&color=2A9D6E" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://general868.github.io/flowbit/"><b>Website</b></a> ·
  <a href="#download">Download</a> ·
  <a href="https://general868.github.io/flowbit/changes/">What's new</a> ·
  <a href="https://github.com/GENERAL868/flowbit/issues/80">Roadmap</a> ·
  <a href="#questions">Questions</a> ·
  <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/screenshots/home-en.png">
    <img src="docs/screenshots/demo-en.webp" width="900" alt="A video that is still downloading in Flowbit's list: pressing play opens it in mpv, and the download goes on behind it">
  </picture>
</p>

## Features

### Stream while it downloads

Press play and the video opens in [mpv](https://mpv.io) while the rest keeps downloading. Choose which files to get, and leave out the ones you don't need.

### Keep track of what you watch

Pick up where you stopped. Episodes are grouped by show, finished ones are marked for you, and posters come from the videos themselves.

<p align="center">
  <img src="docs/screenshots/library-en.png" width="800" alt="Watch library with continue watching and episodes grouped by show">
</p>

### Translate subtitles

Translate SRT, WebVTT and ASS files into 21 languages. Timings, styles and positions stay exactly as they were, and the result is saved next to the video so mpv loads it.

Google Translate works with no setup. You can also use DeepL, LibreTranslate or AI models (Gemini, Groq, OpenRouter, OpenAI, Ollama, or any OpenAI-compatible server), with a setup guide for each inside the app. AI translation follows the context of earlier lines, keeps names consistent, and can write Modern Standard, Gulf, Egyptian or Levantine Arabic.

<p align="center">
  <img src="docs/screenshots/translator-en.png" width="800" alt="Subtitle translator with a file loaded and four translation engines">
</p>

### And more

- **English and Arabic**, with a full right-to-left layout, in light and dark themes
- **Select torrents** or all of them, and remove them together, with or without their files
- **Share** your own files and folders, or create a `.torrent`
- **Speed the way you want it:** connections per torrent, pieces requested at once, and download and upload limits, for everything together or for one torrent
- **One torrent first:** the others make room for it until it's downloaded
- **Listening port** and extra trackers
- **Stop when finished**, or keep seeding the torrents you choose
- **Light in the tray:** about 60 MB with the window closed
- **Updates itself** when you say so, and shows what's new first. It looks for new versions on GitHub once a day, which you can turn off
- **Opens magnet links and `.torrent` files**, without admin rights

## Download

Every link gets the newest version, and shows what to do next.

| Your system | Download | |
|---|---|---|
| **Windows 10 and 11** | **[Installer](https://general868.github.io/flowbit/get/windows/)** | For your account only, without admin rights |
| **Windows**, without installing | [Portable version](https://general868.github.io/flowbit/get/portable/) | Unzip it anywhere. Settings stay in its folder |
| **Ubuntu, Debian, Mint, Pop!_OS** | [.deb package](https://general868.github.io/flowbit/get/deb/) | Installs mpv, the video player, with it |
| **Fedora, RHEL, openSUSE** | [.rpm package](https://general868.github.io/flowbit/get/rpm/) | Installs mpv, the video player, with it |
| **Any other Linux** | [AppImage](https://general868.github.io/flowbit/get/appimage/) | Install mpv first |

For 64-bit computers. On Windows, mpv is included; Linux distributions from 2022 on work. Older versions are on the [Releases page](https://github.com/GENERAL868/flowbit/releases).

## Questions

<details>
<summary><b>Windows says it protected my PC</b></summary>
<br>
Flowbit isn't code-signed yet, so SmartScreen warns about it. Choose <b>More info → Run anyway</b>.
</details>

<details>
<summary><b>Is my file the real one?</b></summary>
<br>
From 0.2.0 on, every file is built on GitHub from this repository, with a signed proof. <a href="https://general868.github.io/flowbit/#check">Check yours on the website</a>: it's compared on your computer and never uploaded. Or use the <a href="https://cli.github.com">GitHub CLI</a>:<br>
<code>gh attestation verify &lt;file&gt; --repo GENERAL868/flowbit</code>
</details>

<details>
<summary><b>A torrent won't start downloading</b></summary>
<br>
Flowbit connects to peers over TCP. Torrents that only have web seeds or only browser (WebRTC) peers won't download.
</details>

<details>
<summary><b>Where are my settings?</b></summary>
<br>
In <code>%LOCALAPPDATA%\app.flowbit.desktop</code> on Windows and <code>~/.local/share/app.flowbit.desktop</code> on Linux. The portable version keeps them in its own folder.
</details>

Flowbit is a general-purpose tool. Please download and share only what you have the right to.

## Built with

- **Torrent engine:** [librqbit](https://github.com/ikatson/rqbit), in Rust
- **App:** [Tauri](https://tauri.app) 2, on the system's webview
- **Player:** [mpv](https://mpv.io), in its own window with its own controls and shortcuts
- **Interface:** plain JavaScript, no build step

## Code signing policy

The Windows files aren't code-signed yet. We plan to apply to the [SignPath Foundation](https://signpath.org), which signs open-source projects for free. If they accept Flowbit, its Windows releases will have: free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **What gets signed:** only `Flowbit.exe` and its installer, built on GitHub from this repository by the [release workflow](.github/workflows/release.yml). mpv comes from its own builder and stays as it is.
- **Committers, reviewers and approvers:** [GENERAL868](https://github.com/GENERAL868). Changes from anyone else are reviewed before they're merged, and each release is approved by hand.
- **Privacy:** [what Flowbit connects to, and who sees what](PRIVACY.md)
- **Uninstalling:** Windows Settings → Apps → Flowbit. For the portable version, delete its folder.

## Contributing

Bug reports, translations and pull requests are welcome.

- [Contributing guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md)
- [Building from source and how the code is laid out](docs/DEVELOPMENT.md)
- [Security policy](SECURITY.md): how to report a problem privately, and what's already protected
- [Roadmap](https://github.com/GENERAL868/flowbit/issues/80) and [changelog](CHANGELOG.md)

## License

[MIT](LICENSE). Third-party parts keep their own licenses: librqbit (Apache-2.0), mpv (GPL-2.0-or-later) and the fonts (SIL OFL 1.1). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
