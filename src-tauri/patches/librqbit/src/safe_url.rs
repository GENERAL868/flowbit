//! Flowbit patch (new file, not part of librqbit 9.0.1): keeps links and trackers from
//! reaching services on this computer.
//!
//! Magnet links and .torrent files come from strangers and name the servers to contact.
//! Pointed at 127.0.0.1, directly, through a redirect or through a domain name, they
//! would make us send requests to local programs that trust this computer (SSRF).

use std::net::{IpAddr, SocketAddr};

use reqwest::{
    ClientBuilder,
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
};
use url::{Host, Url};

const MAX_REDIRECTS: usize = 10;

#[derive(Debug)]
pub struct LoopbackRefused;

impl std::fmt::Display for LoopbackRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("links to this computer aren't allowed")
    }
}

impl std::error::Error for LoopbackRefused {}

pub fn is_loopback_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_unspecified(),
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v4| v4.is_loopback() || v4.is_unspecified())
        }
    }
}

/// Whether a URL names this computer. Reads the host as browsers read http hosts for
/// every scheme, so "127.1", "0x7f000001" and "2130706433" count in udp:// too.
pub fn is_loopback_url(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    match Host::parse(host) {
        Ok(Host::Ipv4(ip)) => is_loopback_ip(ip.into()),
        Ok(Host::Ipv6(ip)) => is_loopback_ip(ip.into()),
        Ok(Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            name == "localhost" || name.ends_with(".localhost")
        }
        Err(_) => false,
    }
}

/// An HTTP client that never connects to this computer: not through a redirect, and not
/// through a domain name that resolves to it
pub fn refuse_loopback(builder: ClientBuilder) -> ClientBuilder {
    builder.dns_resolver(NoLoopback).redirect(Policy::custom(|attempt| {
        if is_loopback_url(attempt.url()) {
            attempt.error(LoopbackRefused)
        } else if attempt.previous().len() > MAX_REDIRECTS {
            attempt.error("too many redirects")
        } else {
            attempt.follow()
        }
    }))
}

struct NoLoopback;

impl Resolve for NoLoopback {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            let allowed: Vec<SocketAddr> = found
                .iter()
                .copied()
                .filter(|a| !is_loopback_ip(a.ip()))
                .collect();
            if allowed.is_empty() && !found.is_empty() {
                return Err(LoopbackRefused.into());
            }
            Ok(Box::new(allowed.into_iter()) as Addrs)
        })
    }
}
