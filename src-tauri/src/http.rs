//! Reading requests to the streaming server. Any program or website on this computer can
//! send it anything, so this is kept apart from the rest, for tests and fuzzing.

use anyhow::Context;

pub struct Request {
    pub method: String,
    pub path: String,
    headers: Vec<(String, String)>,
}

impl Request {
    /// Reads the request line and headers, up to the empty line that ends them
    pub fn parse(head: &[u8]) -> anyhow::Result<Self> {
        let text = std::str::from_utf8(head).context("not utf-8")?;
        let mut lines = text.split("\r\n");
        let mut first = lines.next().unwrap_or_default().split(' ');
        let method = first.next().unwrap_or_default().to_owned();
        let path = first.next().unwrap_or_default().to_owned();
        let headers = lines
            .take_while(|l| !l.is_empty())
            .filter_map(|l| l.split_once(':'))
            .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            .collect();
        Ok(Self {
            method,
            path,
            headers,
        })
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Torrent and file numbers from /stream/<secret>/<torrent id>/<file index>[/<name>],
    /// if the secret is right
    pub fn stream_target(&self, secret: &str) -> Option<(usize, usize)> {
        let mut parts = self.path.trim_start_matches('/').split('/');
        if parts.next()? != "stream" {
            return None;
        }
        if !constant_time_eq(parts.next()?.as_bytes(), secret.as_bytes()) {
            return None;
        }
        Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
    }
}

/// "bytes=a-b", "bytes=a-" or "bytes=-n" as [start, end)
pub fn parse_range(header: &str, len: u64) -> Option<(u64, u64)> {
    let spec = header.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None; // several ranges: not needed by players
    }
    let (start, end) = spec.split_once('-')?;
    let (start, end) = if start.is_empty() {
        let suffix: u64 = end.parse().ok()?;
        (len.saturating_sub(suffix), len)
    } else {
        let start: u64 = start.parse().ok()?;
        let end = if end.is_empty() {
            len
        } else {
            end.parse::<u64>().ok()?.saturating_add(1).min(len)
        };
        (start, end)
    };
    (start < end && start < len).then_some((start, end))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 100)));
        assert_eq!(parse_range("bytes=900-", 1000), Some((900, 1000)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 1000)));
        assert_eq!(parse_range("bytes=990-2000", 1000), Some((990, 1000)));
        for bad in [
            "bytes=1000-",
            "bytes=5-1",
            "bytes=0-1,5-6",
            "bytes=-0",
            "bytes=--1",
            "bytes=-",
            "bytes=99999999999999999999-",
            "bytes= 0-1",
            "0-1",
            "",
        ] {
            assert_eq!(parse_range(bad, 1000), None, "{bad}");
        }
        assert_eq!(parse_range("bytes=0-", 0), None);
        assert_eq!(
            parse_range("bytes=0-18446744073709551615", 1000),
            Some((0, 1000))
        );
    }

    #[test]
    fn only_the_right_secret_opens_a_file() {
        let target = |path: &str| {
            Request::parse(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes())
                .unwrap()
                .stream_target("5ec4e7")
        };
        assert_eq!(target("/stream/5ec4e7/3/1/a%20b.mkv"), Some((3, 1)));
        for bad in [
            "/",
            "/stream",
            "/stream/",
            "/stream//3/1",
            "/stream/5ec4e/3/1",
            "/stream/5ec4e70/3/1",
            "/stream/5EC4E7/3/1",
            "/stream/5ec4e7",
            "/stream/5ec4e7/3",
            "/stream/5ec4e7/-1/0",
            "/stream/5ec4e7/3/../../x",
            "/stream/5ec4e7/3/%2e%2e",
            "/other/5ec4e7/3/1",
            "/stream/5ec4e7/99999999999999999999/0",
            "http://x/stream/5ec4e7/3/1",
        ] {
            assert_eq!(target(bad), None, "{bad}");
        }
    }
}
