//! Requests to the streaming server, which any website open on this computer can send
#![no_main]

#[allow(dead_code)]
#[path = "../../src/http.rs"]
mod http;

libfuzzer_sys::fuzz_target!(|input: (u64, &[u8])| {
    let (len, head) = input;
    let Ok(request) = http::Request::parse(head) else {
        return;
    };
    if request.stream_target("secret").is_some() {
        assert!(request.path.contains("stream/secret/"));
    }
    assert!(request.stream_target("another secret").is_none() || request.path.contains("another"));
    for header in [request.header("range").unwrap_or_default(), &request.method] {
        if let Some((start, end)) = http::parse_range(header, len) {
            assert!(start < end && end <= len);
        }
    }
});
