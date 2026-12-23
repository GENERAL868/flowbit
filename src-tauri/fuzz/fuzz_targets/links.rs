//! Magnet links and web links: whatever a website puts in one, the engine gets a magnet
//! it can read, with no trackers on this computer.
#![no_main]

#[allow(dead_code)]
#[path = "../../src/links.rs"]
mod links;

use librqbit::safe_url::is_loopback_url;
use librqbit_core::magnet::Magnet;
use links::Link;

libfuzzer_sys::fuzz_target!(|text: &str| {
    // Most random text isn't a magnet link, so try it as the rest of one too
    let magnet = format!("magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&{text}");
    for text in [text, &magnet] {
        match links::parse(text) {
            Ok(Link::Magnet(clean)) => {
                let magnet = Magnet::parse(&clean).expect("the engine can't read it");
                assert!(magnet.as_id20().is_some());
                for tracker in &magnet.trackers {
                    assert!(!is_loopback_url(&tracker.parse().unwrap()), "{tracker}");
                }
                // Cleaning a clean link changes nothing
                assert_eq!(links::parse(&clean), Ok(Link::Magnet(clean)));
            }
            Ok(Link::Web(url)) => assert!(!is_loopback_url(&url), "{url}"),
            Err(_) => {}
        }
    }
});
