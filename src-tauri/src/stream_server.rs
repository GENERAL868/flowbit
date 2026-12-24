//! The local HTTP server that streams torrent files to mpv while they download.
//!
//! It only streams: no torrent list, no other API. Websites open in a browser could
//! otherwise reach a server on localhost, so:
//! - URLs carry a random secret, so pages can't guess them to probe or embed files
//! - the Host header must be 127.0.0.1 or localhost, which defeats DNS rebinding
//! - only GET and HEAD, small request headers, and a time limit to send them
//! - a limit on connections at once, so nothing can use up the app's memory and sockets

use std::{io::SeekFrom, net::Ipv4Addr, path::Path, sync::Arc, time::Duration};

use tokio::{
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Semaphore,
};

use crate::{
    engine::Engine,
    http::{parse_range, Request},
};

const MAX_REQUEST_BYTES: usize = 8 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Players need a few. More than a browser opens in all, so a website can't take every
/// place and keep the player out.
const MAX_CONNECTIONS: usize = 512;

pub struct StreamServer {
    pub port: u16,
    pub secret: String,
    /// How long a client gets to send its request
    request_timeout: Duration,
    max_connections: usize,
}

impl StreamServer {
    /// Binds to `preferred_port` on 127.0.0.1, or any free port if it's taken
    pub async fn bind(preferred_port: u16, secret: String) -> anyhow::Result<(Self, TcpListener)> {
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, preferred_port)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?,
        };
        let port = listener.local_addr()?.port();
        Ok((
            Self {
                port,
                secret,
                request_timeout: REQUEST_TIMEOUT,
                max_connections: MAX_CONNECTIONS,
            },
            listener,
        ))
    }

    pub fn url(&self, id: usize, file: usize, name: &str) -> String {
        format!(
            "http://127.0.0.1:{}/stream/{}/{}/{}/{}",
            self.port,
            self.secret,
            id,
            file,
            urlencode(name)
        )
    }
}

pub fn spawn(listener: TcpListener, server: Arc<StreamServer>, engine: std::sync::Weak<Engine>) {
    let places = Arc::new(Semaphore::new(server.max_connections));
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                // Out of sockets, for example: give the others time to close
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            };
            // Full: closes this one, and the others go on
            let Ok(place) = places.clone().try_acquire_owned() else {
                continue;
            };
            let server = server.clone();
            let engine = engine.clone();
            tokio::spawn(async move {
                let _place = place;
                let _ = handle(socket, &server, engine).await;
            });
        }
    });
}

async fn handle(
    mut socket: TcpStream,
    server: &StreamServer,
    engine: std::sync::Weak<Engine>,
) -> anyhow::Result<()> {
    let request =
        match tokio::time::timeout(server.request_timeout, read_request(&mut socket)).await {
            Ok(Ok(r)) => r,
            _ => return respond(&mut socket, 400, "Bad Request", &[]).await,
        };

    // Only our own address, so a website can't reach us through DNS rebinding
    let host_ok = request.header("host").is_some_and(|h| {
        h == format!("127.0.0.1:{}", server.port) || h == format!("localhost:{}", server.port)
    });
    if !host_ok {
        return respond(&mut socket, 403, "Forbidden", &[]).await;
    }
    let head = match request.method.as_str() {
        "GET" => false,
        "HEAD" => true,
        _ => {
            return respond(
                &mut socket,
                405,
                "Method Not Allowed",
                &[("Allow", "GET, HEAD".into())],
            )
            .await
        }
    };

    let Some((id, file)) = request.stream_target(&server.secret) else {
        return respond(&mut socket, 404, "Not Found", &[]).await;
    };
    let Some(engine) = engine.upgrade() else {
        return respond(&mut socket, 503, "Service Unavailable", &[]).await;
    };
    let Ok(handle) = engine.handle(id) else {
        return respond(&mut socket, 404, "Not Found", &[]).await;
    };
    let name = engine
        .files(id)
        .ok()
        .and_then(|files| files.into_iter().find(|f| f.index == file))
        .map(|f| f.name)
        .unwrap_or_default();
    let Ok(mut stream) = handle.stream(file).await else {
        return respond(&mut socket, 404, "Not Found", &[]).await;
    };

    let len = stream.len();
    let content_type = mime_type(&name);
    let (status, start, end) = match request.header("range").map(|r| parse_range(r, len)) {
        None => (200, 0, len),
        Some(Some((start, end))) => (206, start, end),
        Some(None) => {
            return respond(
                &mut socket,
                416,
                "Range Not Satisfiable",
                &[("Content-Range", format!("bytes */{len}"))],
            )
            .await;
        }
    };

    let mut headers = vec![
        ("Content-Type", content_type.to_owned()),
        ("Content-Length", (end - start).to_string()),
        ("Accept-Ranges", "bytes".to_owned()),
    ];
    if status == 206 {
        headers.push((
            "Content-Range",
            format!("bytes {}-{}/{}", start, end.saturating_sub(1), len),
        ));
    }
    let reason = if status == 206 {
        "Partial Content"
    } else {
        "OK"
    };
    write_head(&mut socket, status, reason, &headers).await?;
    if head || start == end {
        return Ok(());
    }
    stream.seek(SeekFrom::Start(start)).await?;
    let mut body = stream.take(end - start);
    tokio::io::copy(&mut body, &mut socket).await?;
    socket.shutdown().await.ok();
    Ok(())
}

async fn read_request(socket: &mut TcpStream) -> anyhow::Result<Request> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = socket.read(&mut chunk).await?;
        anyhow::ensure!(n > 0, "connection closed");
        buf.extend_from_slice(&chunk[..n]);
        anyhow::ensure!(buf.len() <= MAX_REQUEST_BYTES, "request too large");
    }
    Request::parse(&buf)
}

async fn write_head(
    socket: &mut TcpStream,
    status: u16,
    reason: &str,
    headers: &[(&str, String)],
) -> anyhow::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\n"
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    socket.write_all(head.as_bytes()).await?;
    Ok(())
}

async fn respond(
    socket: &mut TcpStream,
    status: u16,
    reason: &str,
    headers: &[(&str, String)],
) -> anyhow::Result<()> {
    let mut all = headers.to_vec();
    all.push(("Content-Length", "0".to_owned()));
    write_head(socket, status, reason, &all).await?;
    socket.shutdown().await.ok();
    Ok(())
}

fn mime_type(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "mkv" | "mka" => "video/x-matroska",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "avi" => "video/x-msvideo",
        "mov" => "video/quicktime",
        "ts" | "m2ts" | "mts" => "video/mp2t",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "opus" | "ogv" => "application/ogg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// 128 random bits from the system's secure random number generator, as hex
pub fn random_secret() -> String {
    let mut bytes = [0u8; 16];
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptGenRandom(
                alg: *mut std::ffi::c_void,
                buf: *mut u8,
                len: u32,
                flags: u32,
            ) -> i32;
        }
        const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 2;
        let status = unsafe {
            BCryptGenRandom(
                std::ptr::null_mut(),
                bytes.as_mut_ptr(),
                bytes.len() as u32,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        };
        assert!(status == 0, "BCryptGenRandom failed");
    }
    #[cfg(not(windows))]
    {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut bytes))
            .expect("no random source");
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef";
    const CONTENT: &[u8] = b"the only thing the server may give";

    /// The server with one finished torrent, with no network beyond 127.0.0.1
    struct Target {
        port: u16,
        id: usize,
        _engine: Arc<Engine>,
        _dir: crate::engine::TestDir,
    }

    async fn start() -> Target {
        start_with(MAX_CONNECTIONS).await
    }

    async fn start_with(max_connections: usize) -> Target {
        let dir = crate::engine::TestDir::new("stream");
        let shared = dir.0.join("shared.mkv");
        std::fs::write(&shared, CONTENT).unwrap();
        std::fs::write(dir.0.join("private.txt"), "private").unwrap();
        let engine = Arc::new(Engine::offline(&dir.0).await);
        let id = engine.share_quietly(&shared).await;
        let (mut server, listener) = StreamServer::bind(0, SECRET.into()).await.unwrap();
        server.request_timeout = Duration::from_millis(400);
        server.max_connections = max_connections;
        let port = server.port;
        spawn(listener, Arc::new(server), Arc::downgrade(&engine));
        Target {
            port,
            id,
            _engine: engine,
            _dir: dir,
        }
    }

    impl Target {
        /// Sends raw bytes, and reads the answer until the server closes
        async fn send(&self, raw: &str) -> String {
            let mut socket = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
            // The server may close before it has read everything
            socket.write_all(raw.as_bytes()).await.ok();
            let mut answer = Vec::new();
            tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut answer))
                .await
                .expect("the server didn't close the connection")
                .ok();
            String::from_utf8(answer).unwrap()
        }

        async fn get(&self, path: &str) -> String {
            let port = self.port;
            self.send(&format!(
                "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
            ))
            .await
        }

        fn path(&self) -> String {
            format!("/stream/{SECRET}/{}/0", self.id)
        }
    }

    fn status(answer: &str) -> &str {
        answer.split(' ').nth(1).unwrap_or("closed")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_player_gets_its_file() {
        let t = start().await;
        let answer = t.get(&format!("{}/shared.mkv", t.path())).await;
        assert_eq!(status(&answer), "200");
        assert!(answer.as_bytes().ends_with(CONTENT), "{answer}");
        assert!(answer.contains("X-Content-Type-Options: nosniff"));
        assert!(answer.contains("Cross-Origin-Resource-Policy: same-origin"));
        // Without CORS headers, a page can't read what it managed to request
        assert!(!answer.to_lowercase().contains("access-control"));

        let (path, port) = (t.path(), t.port);
        let answer = t
            .send(&format!(
                "GET {path} HTTP/1.1\r\nHost: localhost:{port}\r\nRange: bytes=4-7\r\n\r\n"
            ))
            .await;
        assert_eq!(status(&answer), "206");
        assert!(answer.ends_with("\r\n\r\nonly"), "{answer}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn too_many_connections_are_closed() {
        let t = start_with(2).await;
        let first = TcpStream::connect(("127.0.0.1", t.port)).await.unwrap();
        let second = TcpStream::connect(("127.0.0.1", t.port)).await.unwrap();
        assert_eq!(status(&t.get(&t.path()).await), "closed");

        // Their places are free again once they're gone
        drop((first, second));
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(status(&t.get(&t.path()).await), "200");
    }

    // DNS rebinding: a website's own domain pointed at 127.0.0.1 still sends its name
    #[tokio::test(flavor = "multi_thread")]
    async fn websites_are_refused_by_host() {
        let t = start().await;
        let (path, port) = (t.path(), t.port);
        for host in [
            "Host: evil.example\r\n".to_owned(),
            format!("Host: evil.example:{port}\r\n"),
            format!("Host: 127.0.0.1.evil.example:{port}\r\n"),
            format!("Host: 127.0.0.1:{port}.evil.example\r\n"),
            format!("Host: evil@127.0.0.1:{port}\r\n"),
            format!("Host: 127.0.0.1:{}\r\n", port ^ 1),
            "Host: 127.0.0.1\r\n".to_owned(),
            "Host:\r\n".to_owned(),
            format!("X-Forwarded-Host: 127.0.0.1:{port}\r\n"),
            String::new(),
            // The first one counts
            format!("Host: evil.example\r\nHost: 127.0.0.1:{port}\r\n"),
        ] {
            let answer = t.send(&format!("GET {path} HTTP/1.1\r\n{host}\r\n")).await;
            assert_eq!(status(&answer), "403", "{host}");
            assert!(!answer.contains("only"));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn nothing_without_the_secret_or_outside_the_torrent() {
        let t = start().await;
        let id = t.id;
        for path in [
            "/".to_owned(),
            format!("/stream/{id}/0"),
            format!("/stream//{id}/0"),
            format!("/stream/{}/{id}/0", "0".repeat(32)),
            format!("/stream/{}/{id}/0", &SECRET[..31]),
            format!("/stream/{SECRET}/{id}/1"),
            format!("/stream/{SECRET}/{}/0", id + 1),
            format!("/stream/{SECRET}/{id}/../private.txt"),
            format!("/stream/{SECRET}/{id}/..%2fprivate.txt"),
            format!("/stream/{SECRET}/../../private.txt"),
        ] {
            assert_eq!(status(&t.get(&path).await), "404", "{path}");
        }
        // The name after the number is only for show
        let answer = t.get(&format!("{}/../../private.txt", t.path())).await;
        assert!(answer.as_bytes().ends_with(CONTENT));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_reading_is_allowed() {
        let t = start().await;
        let (path, port) = (t.path(), t.port);
        for method in [
            "POST", "PUT", "DELETE", "OPTIONS", "PATCH", "CONNECT", "get",
        ] {
            let raw = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
            assert_eq!(status(&t.send(&raw).await), "405", "{method}");
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn huge_and_broken_requests_are_dropped() {
        let t = start().await;
        let port = t.port;
        let huge = "a".repeat(200 * 1024);
        for raw in [
            format!("GET /{huge} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"),
            format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX: {huge}\r\n\r\n"),
            format!("GET / HTTP/1.1\r\n{}\r\n", "A: b\r\n".repeat(20_000)),
        ] {
            // Closing with data still unread can also reach us as a reset
            let answer = t.send(&raw).await;
            assert!(matches!(status(&answer), "400" | "closed"), "{answer}");
        }
        assert_eq!(status(&t.send("\r\n\r\n").await), "403");
        assert_eq!(status(&t.get(&t.path()).await), "200");
    }

    // Slowloris: connections that never finish their request must not use the server up
    #[tokio::test(flavor = "multi_thread")]
    async fn slow_connections_dont_block_the_player() {
        let t = start().await;
        let mut slow = Vec::new();
        for _ in 0..100 {
            let mut socket = TcpStream::connect(("127.0.0.1", t.port)).await.unwrap();
            socket
                .write_all(b"GET /stream HTTP/1.1\r\nHost:")
                .await
                .unwrap();
            slow.push(socket);
        }
        assert_eq!(status(&t.get(&t.path()).await), "200");

        // One that keeps sending a byte at a time is cut off too
        let mut drip = slow.pop().unwrap();
        let cut_off = async {
            loop {
                tokio::time::sleep(Duration::from_millis(50)).await;
                if drip.write_all(b"a").await.is_err() {
                    break;
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(5), cut_off)
            .await
            .expect("a slow connection was kept open");
        for mut socket in slow {
            let mut answer = String::new();
            tokio::time::timeout(Duration::from_secs(5), socket.read_to_string(&mut answer))
                .await
                .expect("a slow connection was kept open")
                .ok();
            assert_eq!(status(&answer), "400");
        }
    }

    #[test]
    fn secrets_are_128_bits_and_differ() {
        assert_eq!(random_secret().len(), 32);
        assert_ne!(random_secret(), random_secret());
    }
}
