//! What people paste, drop or open as a torrent: magnet links, info hashes and links to
//! .torrent files. They can come from any website, so nothing goes on to the torrent
//! engine as it came: magnet links are rebuilt from the parts we know.

use librqbit::safe_url::is_loopback_url;
use url::{form_urlencoded, Url};

#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    Magnet(String),
    /// http(s) link, expected to give a .torrent file
    Web(Url),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkError {
    NotALink,
    BadMagnet,
    /// Only a BitTorrent v2 hash, which librqbit can't download
    V2Only,
    /// Points at a service on this computer
    ThisComputer,
}

impl std::fmt::Display for LinkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NotALink => "not a magnet link, URL or .torrent file",
            Self::BadMagnet => "the magnet link has no valid info hash",
            Self::V2Only => "BitTorrent v2 torrents aren't supported",
            Self::ThisComputer => "torrent links to this computer aren't allowed",
        })
    }
}

impl std::error::Error for LinkError {}

/// A magnet can list which files to download ("so=0-3,7"). librqbit writes every number
/// down, so "so=0-99999999999" would use up all the memory.
const MAX_SELECTED_FILES: usize = 100_000;

pub fn parse(text: &str) -> Result<Link, LinkError> {
    let text = text.trim();
    if let Some(hash) = info_hash(text) {
        return Ok(Link::Magnet(format!("magnet:?xt=urn:btih:{hash}")));
    }
    if has_scheme(text, "magnet:") {
        return clean_magnet(text).map(Link::Magnet);
    }
    if has_scheme(text, "http://") || has_scheme(text, "https://") {
        let url = Url::parse(text).map_err(|_| LinkError::NotALink)?;
        if is_loopback_url(&url) {
            return Err(LinkError::ThisComputer);
        }
        return Ok(Link::Web(url));
    }
    Err(LinkError::NotALink)
}

/// Whether text is meant as a link, valid or not (a file path isn't)
pub fn looks_like_link(text: &str) -> bool {
    parse(text) != Err(LinkError::NotALink)
}

fn has_scheme(text: &str, scheme: &str) -> bool {
    text.get(..scheme.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
}

/// A v1 info hash, 40 hex digits or 32 base32 characters, as librqbit reads it
fn info_hash(s: &str) -> Option<String> {
    let hex = s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let base32 = s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_alphabetic() || (b'2'..=b'7').contains(&b));
    if hex {
        Some(s.to_ascii_lowercase())
    } else if base32 {
        Some(s.to_ascii_uppercase())
    } else {
        None
    }
}

/// What to call a link until the torrent's name is known
pub fn display_name(link: &Link) -> String {
    match link {
        Link::Magnet(magnet) => Url::parse(magnet)
            .ok()
            .and_then(|url| {
                url.query_pairs()
                    .find(|(k, v)| k == "dn" && !v.trim().is_empty())
                    .map(|(_, name)| name.into_owned())
            })
            .unwrap_or_else(|| {
                let hash = magnet.strip_prefix("magnet:?xt=urn:btih:");
                let hash = hash.unwrap_or(magnet).split('&').next();
                hash.unwrap_or_default().to_owned()
            }),
        Link::Web(url) => {
            let file = url.path().rsplit('/').next().unwrap_or_default();
            let host = url.host_str().unwrap_or_default();
            format!("{host}/{file}")
        }
    }
}

/// Whether a magnet link is made for browsers (WebTorrent, with only ws:// trackers) or
/// for downloading from a web server. librqbit can do neither, so unless somebody shares
/// it with a regular torrent app, nothing will come.
pub fn is_web_only(magnet: &str) -> bool {
    let Ok(url) = Url::parse(magnet.trim()) else {
        return false;
    };
    let mut trackers = Vec::new();
    let mut web_seeds = false;
    for (key, value) in url.query_pairs() {
        let key = key.to_ascii_lowercase();
        match key.split('.').next().unwrap_or_default() {
            "tr" => trackers.push(value.into_owned()),
            "ws" | "as" => web_seeds = true,
            _ => {}
        }
    }
    url.scheme() == "magnet" && only_for_the_web(&trackers, web_seeds)
}

pub fn only_for_the_web(trackers: &[String], web_seeds: bool) -> bool {
    let browser = |t: &String| has_scheme(t, "ws://") || has_scheme(t, "wss://");
    if trackers.is_empty() {
        web_seeds
    } else {
        trackers.iter().all(browser)
    }
}

/// Keeps the info hash, name, chosen files, and trackers that aren't on this computer
fn clean_magnet(magnet: &str) -> Result<String, LinkError> {
    let url = Url::parse(magnet).map_err(|_| LinkError::BadMagnet)?;
    let mut hash = None;
    let mut v2 = false;
    let mut rest = form_urlencoded::Serializer::new(String::new());
    for (key, value) in url.query_pairs() {
        // "tr.1", "tr.2"… is another way to list several
        let key = key.to_ascii_lowercase();
        match key.split('.').next().unwrap_or_default() {
            "xt" => {
                if has_scheme(&value, "urn:btih:") {
                    hash = hash.or_else(|| info_hash(&value["urn:btih:".len()..]));
                } else if has_scheme(&value, "urn:btmh:") {
                    v2 = true;
                }
            }
            "tr" if Url::parse(&value).is_ok_and(|t| !is_loopback_url(&t)) => {
                rest.append_pair("tr", &value);
            }
            "dn" => {
                rest.append_pair("dn", &value);
            }
            "so" if selected_files(&value) <= MAX_SELECTED_FILES => {
                rest.append_pair("so", &value);
            }
            _ => {}
        }
    }
    let hash = hash.ok_or(if v2 {
        LinkError::V2Only
    } else {
        LinkError::BadMagnet
    })?;
    let rest = rest.finish();
    let separator = if rest.is_empty() { "" } else { "&" };
    Ok(format!("magnet:?xt=urn:btih:{hash}{separator}{rest}"))
}

/// How many files "0-3,7" chooses
fn selected_files(list: &str) -> usize {
    list.split(',')
        .map(|part| match part.split_once('-') {
            Some((start, end)) => match (start.parse::<usize>(), end.parse::<usize>()) {
                (Ok(start), Ok(end)) => end.saturating_sub(start).saturating_add(1),
                _ => 0,
            },
            None => 1,
        })
        .fold(0, usize::saturating_add)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = "cab507494d02ebb1178b38f2e9d7be299c86b862";

    fn magnet(query: &str) -> String {
        match parse(&format!("magnet:?xt=urn:btih:{HASH}&{query}")) {
            Ok(Link::Magnet(m)) => m,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn hashes_and_magnets_in_every_spelling() {
        let clean = format!("magnet:?xt=urn:btih:{HASH}");
        for text in [
            HASH.to_owned(),
            format!("  {}\n", HASH.to_uppercase()),
            format!("MAGNET:?XT=URN:BTIH:{HASH}"),
        ] {
            assert_eq!(parse(&text), Ok(Link::Magnet(clean.clone())), "{text}");
        }
        assert_eq!(
            parse("z7qrdhysjca4u4hxgbxtfyusdfgirqmv"),
            Ok(Link::Magnet(
                "magnet:?xt=urn:btih:Z7QRDHYSJCA4U4HXGBXTFYUSDFGIRQMV".into()
            ))
        );
    }

    #[test]
    fn what_isnt_a_torrent_link() {
        for text in [
            "",
            "hello",
            "C:\\a.torrent",
            "ftp://a/b",
            "file:///etc/passwd",
            "http://",
        ] {
            assert_eq!(parse(text), Err(LinkError::NotALink), "{text}");
        }
        for text in ["magnet:", "magnet:?dn=x", "magnet:?xt=urn:btih:123"] {
            assert_eq!(parse(text), Err(LinkError::BadMagnet), "{text}");
        }
        let v2 = format!("magnet:?xt=urn:btmh:1220{}", "a".repeat(64));
        assert_eq!(parse(&v2), Err(LinkError::V2Only));
    }

    #[test]
    fn trackers_on_this_computer_are_removed() {
        for host in [
            "127.0.0.1",
            "127.1",
            "127.1.2.3:80",
            "2130706433",
            "0x7f000001",
            "0177.0.0.1",
            "0.0.0.0",
            "localhost",
            "LOCALHOST.",
            "a.localhost",
            "[::1]",
            "[::]",
            "[::ffff:127.0.0.1]",
            "user@127.0.0.1",
        ] {
            for scheme in ["http", "https", "udp"] {
                let tracker = format!("tr={scheme}://{host}/announce");
                assert_eq!(magnet(&tracker), magnet(""), "{tracker}");
                assert_eq!(
                    magnet(&tracker.replace("tr=", "TR.1=")),
                    magnet(""),
                    "{tracker}"
                );
            }
            let link = format!("http://{host}/a.torrent");
            assert_eq!(parse(&link), Err(LinkError::ThisComputer), "{link}");
        }
        assert!(magnet("tr=udp%3A%2F%2Ftracker.example.org%3A1337&dn=a+b")
            .ends_with("&tr=udp%3A%2F%2Ftracker.example.org%3A1337&dn=a+b"));
        assert!(matches!(
            parse("http://192.168.1.5:8080/a"),
            Ok(Link::Web(_))
        ));
        assert!(matches!(
            parse("https://example.org/a.torrent"),
            Ok(Link::Web(_))
        ));
    }

    #[test]
    fn a_magnet_cant_use_up_the_memory() {
        assert!(magnet("so=0-3,7").ends_with("&so=0-3%2C7"));
        for so in [
            "0-99999999999",
            "0-18446744073709551615",
            "0-60000,0-60000",
            "5-1,0-200000",
        ] {
            assert_eq!(magnet(&format!("so={so}")), magnet(""), "{so}");
        }
    }

    // librqbit panics on a v2 hash written as 56 base32 characters, which would close
    // Flowbit; v2 hashes never get that far
    #[test]
    fn a_magnet_cant_crash_the_engine() {
        let bad = format!("xt=urn:btmh:1220{}", "A".repeat(56));
        assert_eq!(magnet(&bad), magnet(""));
    }

    #[test]
    fn links_made_for_the_web() {
        let m = |rest: &str| is_web_only(&format!("magnet:?xt=urn:btih:{HASH}{rest}"));
        assert!(m("&tr=wss%3A%2F%2Ftracker.example&tr.1=ws://b.example"));
        assert!(m("&ws=https://example.org/a.mkv"));
        assert!(!m(""));
        assert!(!m("&tr=wss://a.example&tr=udp://b.example:80"));
        assert!(!m("&ws=https://example.org/a.mkv&tr=udp://b.example:80"));
        assert!(!is_web_only("https://example.org/?tr=wss://a.example"));
    }

    #[test]
    fn names_while_opening() {
        let name = |text: &str| display_name(&parse(text).unwrap());
        assert_eq!(name(&format!("magnet:?xt=urn:btih:{HASH}&dn=A+b")), "A b");
        assert_eq!(name(HASH), HASH);
        assert_eq!(
            name("https://example.org/get/a.torrent?key=secret"),
            "example.org/a.torrent"
        );
    }
}
