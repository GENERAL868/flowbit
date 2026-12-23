//! What went wrong, as a code the window has a clear text for, in the user's language
//! (problem.<code> in ui/i18n.js), with the technical details next to it.

use librqbit::safe_url::LoopbackRefused;
use serde::Serialize;

use crate::links::LinkError;

#[derive(Debug, Clone, Serialize)]
pub struct UserError {
    pub code: &'static str,
    pub detail: String,
    /// The link or file it was about, to show it and to try again
    pub source: Option<String>,
}

impl UserError {
    pub fn about(mut self, source: &str) -> Self {
        self.source = Some(source.to_owned());
        self
    }

    pub fn sharing(e: anyhow::Error) -> Self {
        Self {
            code: "share-failed",
            detail: format!("{e:#}"),
            source: None,
        }
    }
}

/// An error whose code is known where it happens
#[derive(Debug)]
struct Coded(&'static str, String);

impl std::fmt::Display for Coded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

impl std::error::Error for Coded {}

pub fn coded(code: &'static str, detail: impl Into<String>) -> anyhow::Error {
    anyhow::Error::new(Coded(code, detail.into()))
}

impl From<anyhow::Error> for UserError {
    fn from(e: anyhow::Error) -> Self {
        Self {
            code: code_of(&e),
            detail: format!("{e:#}"),
            source: None,
        }
    }
}

/// The torrent engine couldn't start
impl From<String> for UserError {
    fn from(detail: String) -> Self {
        Self {
            code: "engine",
            detail,
            source: None,
        }
    }
}

fn code_of(e: &anyhow::Error) -> &'static str {
    for cause in e.chain() {
        if let Some(Coded(code, _)) = cause.downcast_ref() {
            return code;
        }
        if let Some(link) = cause.downcast_ref::<LinkError>() {
            return match link {
                LinkError::NotALink => "not-a-link",
                LinkError::BadMagnet => "bad-magnet",
                LinkError::V2Only => "v2-only",
                LinkError::ThisComputer => "this-computer",
            };
        }
        if cause.is::<LoopbackRefused>() {
            return "this-computer";
        }
    }
    os_error_code(&format!("{e:#}")).unwrap_or("unknown")
}

/// Why a download stopped, from librqbit's description of it. It only keeps the text of
/// the system's error, which always ends in "(os error N)".
pub fn download_error(text: &str) -> UserError {
    UserError {
        code: os_error_code(text).unwrap_or("download-error"),
        detail: text.trim().to_owned(),
        source: None,
    }
}

fn os_error_code(text: &str) -> Option<&'static str> {
    text.match_indices("(os error ").find_map(|(at, start)| {
        let rest = &text[at + start.len()..];
        let number = rest.split(')').next()?.parse().ok()?;
        disk_code(number)
    })
}

#[cfg(windows)]
fn disk_code(error: i32) -> Option<&'static str> {
    Some(match error {
        // ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL
        112 | 39 => "disk-full",
        // ERROR_ACCESS_DENIED, ERROR_WRITE_PROTECT, and files another program holds
        5 | 19 | 32 | 33 => "no-permission",
        // Files, folders, drives and network shares that are gone
        2 | 3 | 15 | 21 | 53 | 55 | 64 | 67 | 433 | 1006 | 1167 => "folder-missing",
        _ => return None,
    })
}

#[cfg(not(windows))]
fn disk_code(error: i32) -> Option<&'static str> {
    Some(match error {
        // ENOSPC, EDQUOT
        28 | 122 => "disk-full",
        // EPERM, EACCES, EROFS
        1 | 13 | 30 => "no-permission",
        // ENOENT, ENXIO, ENODEV, ENOTDIR
        2 | 6 | 19 | 20 => "folder-missing",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;

    #[test]
    fn disk_problems_are_recognized() {
        #[cfg(windows)]
        let (full, denied, gone) = (112, 5, 3);
        #[cfg(not(windows))]
        let (full, denied, gone) = (28, 13, 2);
        for (number, code) in [
            (full, "disk-full"),
            (denied, "no-permission"),
            (gone, "folder-missing"),
        ] {
            let io = std::io::Error::from_raw_os_error(number);
            // As the engine reports a download that stopped
            let fatal = anyhow::Error::new(io).context("error writing to file 3");
            let text = format!("{:?}", anyhow::anyhow!("fatal error: {fatal:?}"));
            assert_eq!(download_error(&text).code, code, "{text}");
            // And when adding
            let io = std::io::Error::from_raw_os_error(number);
            let e = Err::<(), _>(io)
                .context("error creating a file")
                .unwrap_err();
            assert_eq!(UserError::from(e).code, code);
        }
        assert_eq!(download_error("something else").code, "download-error");
        assert_eq!(download_error("(os error )").code, "download-error");
        assert_eq!(UserError::from(anyhow::anyhow!("x")).code, "unknown");
    }

    #[test]
    fn known_codes_survive_added_context() {
        let e = coded("timeout", "took too long").context("couldn't open the link");
        let e = UserError::from(e);
        assert_eq!(e.code, "timeout");
        assert_eq!(e.detail, "couldn't open the link: took too long");
        let e = UserError::from(anyhow::Error::new(LinkError::ThisComputer));
        assert_eq!(e.code, "this-computer");
    }
}
