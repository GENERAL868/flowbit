# Privacy policy

Flowbit has no account, no ads and no analytics. Its developers don't receive any information about you or what you download, and have no server that could.

This page lists every connection Flowbit makes, and who can see what.

## Downloading and sharing torrents

BitTorrent works by connecting people to each other, so while you have torrents in Flowbit:

- **Other people sharing the same torrent** see your IP address, port and progress, and that you use Flowbit. They tell each other who else is sharing it, and Flowbit does too (peer exchange).
- **Trackers**, the servers named in a torrent or added by you in Preferences, get the torrent's id, your IP address and port, and how much you've downloaded and shared.
- **The DHT**, a public network of torrent clients, is asked who shares a torrent. Flowbit takes part in it while it runs, also without torrents in the list. It joins through `dht.transmissionbt.com` and `dht.libtorrent.org`.
- **Your local network** is told which torrents you have, to find other clients in it. Your router is asked to open Flowbit's port (UPnP).

Remove or pause a torrent to stop taking part in it, and quit Flowbit to end every connection. A link to a `.torrent` file is downloaded from the website it points to, which sees your IP address.

## Looking for updates

Once a day, Flowbit reads one file from its releases on GitHub to find out if there's a new version. GitHub sees your IP address and the version you have. Turn it off in Preferences → Updates. The update itself is only downloaded when you choose to. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

## Translating subtitles

Only when you press Translate, the text of that subtitle file is sent to the service you chose, with your API key if it needs one. Nothing else about you or the video is sent.

| Service | Privacy policy |
|---|---|
| Google Translate, Gemini | [Google](https://policies.google.com/privacy) |
| DeepL | [DeepL](https://www.deepl.com/privacy) |
| Groq | [Groq](https://groq.com/privacy-policy) |
| OpenRouter | [OpenRouter](https://openrouter.ai/privacy) |
| OpenAI | [OpenAI](https://openai.com/policies/privacy-policy/) |
| Ollama, LibreTranslate, your own server | Stays with the server at the address you set, by default your own computer |

## What stays on your computer

Your torrents, watch library, posters, preferences and API keys are only stored on your computer. API keys are encrypted for your Windows account; on Linux they're in a file only your account can read. [Where the files are](docs/DEVELOPMENT.md#notes).

## Parts from others

Flowbit's window uses the web view of your system: [Microsoft Edge WebView2](https://learn.microsoft.com/en-us/legal/microsoft-edge/privacy) on Windows, where Windows' own settings for diagnostic data apply, and WebKitGTK on Linux. If WebView2 is missing, the installer downloads it from Microsoft. Videos play in mpv, which only connects to Flowbit on your own computer.

## The website

[Flowbit's website](https://general868.github.io/flowbit/) has no cookies, analytics or parts from other sites. When you check a file there, it's read on your computer and never uploaded. It's hosted on GitHub Pages, so GitHub sees the IP address of visitors.

## Changes and questions

Changes to this page are in [its history](https://github.com/GENERAL868/flowbit/commits/main/PRIVACY.md). Questions are welcome in [an issue](https://github.com/GENERAL868/flowbit/issues).
