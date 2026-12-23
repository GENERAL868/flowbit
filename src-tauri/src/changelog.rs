//! What's new in each version, from CHANGELOG.md and CHANGELOG.ar.md. They're part of the
//! app, to show after an update; for a newer version the same texts come with the update.

use semver::Version;
use serde::{Deserialize, Serialize};

const ENGLISH: &str = include_str!("../../CHANGELOG.md");
const ARABIC: &str = include_str!("../../CHANGELOG.ar.md");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub version: Version,
    #[serde(default)]
    pub date: String,
    /// Markdown, as in the changelog
    #[serde(default)]
    pub en: String,
    /// Empty when there's no translation
    #[serde(default)]
    pub ar: String,
}

impl Release {
    pub fn is_security(&self) -> bool {
        self.en.lines().any(|l| l.trim() == "### Security")
    }
}

/// The versions after `after`, up to and including `until`, newest first
pub fn between(mut releases: Vec<Release>, after: &Version, until: &Version) -> Vec<Release> {
    releases.retain(|r| r.version > *after && r.version <= *until);
    releases.sort_by(|a, b| b.version.cmp(&a.version));
    releases.truncate(20);
    releases
}

/// Every version up to this one
pub fn built_in() -> Vec<Release> {
    let arabic = parse(ARABIC);
    parse(ENGLISH)
        .into_iter()
        .map(|(version, date, en)| {
            let ar = arabic.iter().find(|(v, ..)| *v == version);
            Release {
                ar: ar.map(|(_, _, text)| text.clone()).unwrap_or_default(),
                version,
                date,
                en,
            }
        })
        .collect()
}

/// Splits a changelog at its "## [1.2.3] - 2026-01-31" lines. "Unreleased" is left out.
fn parse(changelog: &str) -> Vec<(Version, String, String)> {
    let mut releases: Vec<(Version, String, String)> = Vec::new();
    let mut wanted = false;
    for line in changelog.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            let (version, date) = title.split_once(" - ").unwrap_or((title, ""));
            let version = Version::parse(version.trim().trim_matches(['[', ']']));
            wanted = version.is_ok();
            if let Ok(version) = version {
                releases.push((version, date.trim().to_owned(), String::new()));
            }
        } else if line.starts_with('[') && line.contains("]: ") {
            wanted = false; // the links at the end
        } else if let (true, Some((.., text))) = (wanted, releases.last_mut()) {
            text.push_str(line);
            text.push('\n');
        }
    }
    for (.., text) in &mut releases {
        *text = text.trim().to_owned();
    }
    releases
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(version: &str) -> Version {
        Version::parse(version).unwrap()
    }

    #[test]
    fn splits_a_changelog_into_versions() {
        let text = "# Changelog\r\n\r\n## [Unreleased]\r\n\r\n- Secret\r\n\r\n## [0.3.0] - 2027-01-02\r\n\r\n### Added\r\n\r\n- One\r\n  more\r\n\r\n## [0.2.0]\n- Two\n\n[0.3.0]: https://example.com\n";
        assert_eq!(
            parse(text),
            [
                (
                    v("0.3.0"),
                    "2027-01-02".into(),
                    "### Added\n\n- One\n  more".into()
                ),
                (v("0.2.0"), String::new(), "- Two".into()),
            ]
        );
    }

    #[test]
    fn the_changelog_describes_this_version_in_both_languages() {
        let current = v(env!("CARGO_PKG_VERSION"));
        let releases = built_in();
        let this = releases.iter().find(|r| r.version == current).unwrap();
        assert!(!this.en.is_empty() && !this.ar.is_empty());
        assert_eq!(
            this.en.matches("\n- ").count(),
            this.ar.matches("\n- ").count(),
            "the translation has other points"
        );
    }

    #[test]
    fn shows_every_version_that_was_skipped() {
        let release = |version| Release {
            version: v(version),
            date: String::new(),
            en: String::new(),
            ar: String::new(),
        };
        let all = ["0.2.0", "0.4.0", "0.3.0", "0.5.0"].map(release).to_vec();
        let shown = between(all, &v("0.2.0"), &v("0.4.0"));
        let shown: Vec<_> = shown.iter().map(|r| r.version.to_string()).collect();
        assert_eq!(shown, ["0.4.0", "0.3.0"]);
    }
}
