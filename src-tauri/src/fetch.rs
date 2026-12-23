//! Downloads .torrent files from web links

use std::time::Duration;

use librqbit::safe_url::{refuse_loopback, LoopbackRefused};
use url::Url;

use crate::{engine::MAX_TORRENT_FILE, errors::coded};

pub enum Fetched {
    File(Vec<u8>),
    /// Some torrent sites answer a download link with a redirect to a magnet link
    Magnet(String),
}

/// Gets what a link points to, never from this computer (redirects and domain names
/// included) and never more than a .torrent file can have
pub async fn torrent(url: Url) -> anyhow::Result<Fetched> {
    download(client(reqwest::Client::builder())?, url).await
}

fn client(builder: reqwest::ClientBuilder) -> reqwest::Result<reqwest::Client> {
    refuse_loopback(builder)
        .user_agent(concat!("Flowbit ", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(90))
        .build()
}

async fn download(client: reqwest::Client, url: Url) -> anyhow::Result<Fetched> {
    let mut response = client.get(url).send().await.map_err(connection_error)?;
    let status = response.status();
    if status.is_redirection() {
        let location = response
            .headers()
            .get("location")
            .and_then(|l| l.to_str().ok())
            .unwrap_or_default();
        if location.to_ascii_lowercase().starts_with("magnet:") {
            return Ok(Fetched::Magnet(location.to_owned()));
        }
    }
    if !status.is_success() {
        let code = match status.as_u16() {
            404 | 410 => "link-gone",
            401 | 403 | 407 => "link-denied",
            _ => "link-status",
        };
        return Err(coded(code, format!("the link answered {status}")));
    }
    let page = response
        .headers()
        .get("content-type")
        .and_then(|t| t.to_str().ok())
        .is_some_and(|t| t.to_ascii_lowercase().starts_with("text/html"));
    if response.content_length().unwrap_or(0) > MAX_TORRENT_FILE {
        return Err(too_big());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(connection_error)? {
        if (bytes.len() + chunk.len()) as u64 > MAX_TORRENT_FILE {
            return Err(too_big());
        }
        bytes.extend_from_slice(&chunk);
    }
    // Some sites send .torrent files as text/html too
    if page && !bytes.starts_with(b"d") {
        return Err(coded("web-page", "the link opens a web page (text/html)"));
    }
    Ok(Fetched::File(bytes))
}

fn too_big() -> anyhow::Error {
    coded("too-big", "the file is too big for a .torrent")
}

fn connection_error(e: reqwest::Error) -> anyhow::Error {
    // Only the site: links of private trackers have the user's key in them
    let site = e.url().and_then(|u| u.host_str()).unwrap_or_default();
    let context = format!("couldn't open the link on {site}");
    let (timeout, redirect) = (e.is_timeout(), e.is_redirect());
    let e = anyhow::Error::new(e.without_url());
    let refused = e.chain().any(|cause| cause.is::<LoopbackRefused>());
    if refused || redirect {
        return e.context(context); // to this computer, or in circles
    }
    let code = if timeout { "timeout" } else { "no-connection" };
    coded(code, format!("{context}: {e:#}"))
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// Opens a link on "site.test", a website that gives these answers in turn, and says
    /// how many requests it got
    async fn open(answers: Vec<String>) -> (anyhow::Result<Fetched>, usize) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let requests = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = requests.clone();
        let site = tokio::spawn(async move {
            for answer in answers {
                let (mut socket, _) = listener.accept().await.unwrap();
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let mut request = [0; 2048];
                let _ = socket.read(&mut request).await;
                let answer = answer.replace("PORT", &address.port().to_string());
                socket.write_all(answer.as_bytes()).await.ok();
            }
        });
        // Only this name leads to the test server; everything else is looked up as usual
        let builder = reqwest::Client::builder()
            .no_proxy()
            .resolve("site.test", address);
        let url = format!("http://site.test:{}/a.torrent", address.port());
        let result = download(client(builder).unwrap(), url.parse().unwrap()).await;
        site.abort();
        (result, requests.load(std::sync::atomic::Ordering::SeqCst))
    }

    fn redirect(to: &str) -> String {
        format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    }

    fn ok(body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
    }

    #[tokio::test]
    async fn a_website_cant_redirect_to_this_computer() {
        for host in ["127.0.0.1", "localhost", "[::1]", "127.1", "0.0.0.0"] {
            let to = format!("http://{host}:PORT/admin");
            let (result, requests) = open(vec![redirect(&to), ok("private")]).await;
            let err = result.err().expect("followed the redirect");
            assert!(err.chain().any(|e| e.is::<LoopbackRefused>()), "{err:?}");
            assert_eq!(requests, 1, "{to}");
        }
    }

    // A domain name of the attacker's that resolves to 127.0.0.1
    #[tokio::test]
    async fn a_name_cant_lead_to_this_computer() {
        let url = "http://localhost:9/a.torrent".parse().unwrap();
        let err = torrent(url).await.err().expect("connected");
        assert!(err.chain().any(|e| e.is::<LoopbackRefused>()), "{err:?}");
    }

    #[tokio::test]
    async fn redirects_to_files_and_magnets_work() {
        let (result, _) = open(vec![redirect("http://site.test:PORT/b"), ok("d1:ae")]).await;
        assert!(matches!(result.unwrap(), Fetched::File(b) if b == b"d1:ae"));
        let (result, _) = open(vec![redirect("magnet:?xt=urn:btih:abc")]).await;
        assert!(matches!(result.unwrap(), Fetched::Magnet(m) if m == "magnet:?xt=urn:btih:abc"));
    }

    #[tokio::test]
    async fn links_that_dont_work_say_why() {
        let answer = |status: &str| {
            format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
        };
        let page = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: 6\r\n\r\n<html>";
        for (answers, code) in [
            (vec![answer("404 Not Found")], "link-gone"),
            (vec![answer("403 Forbidden")], "link-denied"),
            (vec![answer("500 Oops")], "link-status"),
            (vec![page.to_owned()], "web-page"),
            (vec![redirect("http://127.0.0.1/")], "this-computer"),
            (vec![String::new()], "no-connection"),
        ] {
            let e = crate::errors::UserError::from(open(answers).await.0.err().unwrap());
            assert_eq!(e.code, code, "{}", e.detail);
        }
        let url = "https://nowhere.invalid/a.torrent?key=secret"
            .parse()
            .unwrap();
        let e = crate::errors::UserError::from(torrent(url).await.err().unwrap());
        assert_eq!(e.code, "no-connection", "{}", e.detail);
        assert!(!e.detail.contains("secret"), "{}", e.detail);
    }

    #[tokio::test]
    async fn endless_files_are_cut_off() {
        let (result, _) = open(vec![format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            MAX_TORRENT_FILE + 1
        )])
        .await;
        assert!(result.is_err());
        // Without saying how long it is
        let body = "a".repeat(MAX_TORRENT_FILE as usize + 1);
        let (result, _) = open(vec![format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}"
        )])
        .await;
        let err = result.err().expect("read an endless file");
        assert!(err.to_string().contains("too big"), "{err:?}");
    }
}
