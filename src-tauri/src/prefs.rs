use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// User preferences, saved as JSON in the app's data folder.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Prefs {
    pub download_dir: String,
    /// KB/s, 0 means unlimited
    pub download_limit: u32,
    pub upload_limit: u32,
    /// Most people a torrent is connected to at once
    pub connections: u32,
    /// Blocks of 16 KB asked for at once from each of them
    pub request_window: u32,
    /// "system", "light" or "dark"
    pub theme: String,
    pub minimize_to_tray: bool,
    /// Pause torrents when they finish downloading, instead of seeding them
    pub stop_seeding_when_done: bool,
    pub sounds: bool,
    pub notifications: bool,
    /// Look for new versions of Flowbit once a day
    pub check_updates: bool,
    pub sort_by_name: bool,
    /// Preferred subtitle languages for mpv, comma separated
    pub subtitle_languages: String,
    /// Preferred audio languages for mpv, comma separated (empty: the file's default)
    pub audio_languages: String,
    /// 0 picks a free port at random
    pub listen_port: u16,
    pub trackers: Vec<String>,
    /// Info hash of the torrent the others make room for, or empty
    pub first_torrent: String,
    /// Whether the window already asked to open magnet links and .torrent files
    pub handlers_set_up: bool,
    /// "system", "en" or "ar"
    pub language: String,
    /// Subtitle translator: "google", "microsoft" or "ollama"
    pub sub_engine: String,
    pub sub_target: String,
    pub sub_model: String,
    /// Address of a LibreTranslate server (usually one running on this computer)
    pub sub_libre_url: String,
    /// AI service for the "ai" engine: gemini, groq, openrouter, openai, ollama, custom
    pub sub_ai_provider: String,
    /// Model name; empty uses the service's default
    pub sub_ai_model: String,
    /// Chat completions address for the "custom" AI service
    pub sub_ai_url: String,
    /// Arabic style for AI translations: msa, gulf, egyptian, levantine
    pub sub_arabic_style: String,
    /// Names and terms the AI keeps as written
    pub sub_glossary: String,
    pub sub_rtl_fix: bool,
    pub sub_bilingual: bool,
}

/// The highest speed limit, in KB/s. In bytes it still fits in 32 bits.
pub const MAX_LIMIT: u32 = 4_000_000;

impl Default for Prefs {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir().to_string_lossy().into_owned(),
            download_limit: 0,
            upload_limit: 0,
            connections: 128,
            request_window: 128,
            theme: "system".into(),
            minimize_to_tray: true,
            stop_seeding_when_done: true,
            sounds: true,
            notifications: true,
            check_updates: true,
            sort_by_name: true,
            subtitle_languages: "ar,ara,en,eng".into(),
            audio_languages: String::new(),
            listen_port: 0,
            trackers: Vec::new(),
            first_torrent: String::new(),
            handlers_set_up: false,
            language: "system".into(),
            sub_engine: "google".into(),
            sub_target: "ar".into(),
            sub_model: String::new(),
            sub_libre_url: "http://127.0.0.1:5000".into(),
            sub_ai_provider: "gemini".into(),
            sub_ai_model: String::new(),
            sub_ai_url: String::new(),
            sub_arabic_style: "msa".into(),
            sub_glossary: String::new(),
            sub_rtl_fix: true,
            sub_bilingual: false,
        }
    }
}

impl Prefs {
    pub fn load(data_dir: &Path) -> Self {
        let mut prefs: Self = std::fs::read(path(data_dir))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        // 1.1 had Ollama as its own engine; it's one of the AI services now
        if prefs.sub_engine == "ollama" {
            prefs.sub_engine = "ai".into();
            prefs.sub_ai_provider = "ollama".into();
            if prefs.sub_ai_model.is_empty() {
                prefs.sub_ai_model = prefs.sub_model.clone();
            }
        }
        prefs.within_bounds()
    }

    /// Numbers that could stop downloads, or use up the computer, are kept in a safe range:
    /// prefs.json can be edited by hand, or damaged
    pub fn within_bounds(mut self) -> Self {
        self.connections = self.connections.clamp(10, 500);
        self.request_window = self.request_window.clamp(16, 512);
        self.download_limit = self.download_limit.min(MAX_LIMIT);
        self.upload_limit = self.upload_limit.min(MAX_LIMIT);
        self
    }

    /// Preferences as the window sends them. The download folder isn't taken from there: it
    /// only changes in its own dialog, so nothing in the window can have files saved elsewhere.
    /// Which torrent goes first has its own command too.
    pub fn sent_by_window(self, now: &Self) -> Self {
        Self {
            download_dir: now.download_dir.clone(),
            first_torrent: now.first_torrent.clone(),
            ..self.within_bounds()
        }
    }

    /// Everything on the Preferences page as it is at first, except the language, the download
    /// folder, and what belongs to the subtitle translator
    pub fn restored(&self) -> Self {
        let first = Self::default();
        Self {
            theme: first.theme,
            download_limit: first.download_limit,
            upload_limit: first.upload_limit,
            connections: first.connections,
            request_window: first.request_window,
            minimize_to_tray: first.minimize_to_tray,
            stop_seeding_when_done: first.stop_seeding_when_done,
            sounds: first.sounds,
            notifications: first.notifications,
            check_updates: first.check_updates,
            sort_by_name: first.sort_by_name,
            subtitle_languages: first.subtitle_languages,
            audio_languages: first.audio_languages,
            listen_port: first.listen_port,
            trackers: first.trackers,
            ..self.clone()
        }
    }

    pub fn save(&self, data_dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(data_dir)?;
        // Write to a temporary file first, so a crash can't leave half a file
        let tmp = data_dir.join("prefs.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path(data_dir))?;
        Ok(())
    }
}

fn path(data_dir: &Path) -> PathBuf {
    data_dir.join("prefs.json")
}

fn default_download_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("Downloads"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_stay_in_a_safe_range() {
        let dir = std::env::temp_dir().join(format!("flowbit-prefs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |json: &str| {
            std::fs::write(path(&dir), json).unwrap();
            let p = Prefs::load(&dir);
            (p.connections, p.request_window)
        };
        assert_eq!(load("{}"), (128, 128));
        assert_eq!(load(r#"{"connections":0,"requestWindow":0}"#), (10, 16));
        assert_eq!(
            load(r#"{"connections":4294967295,"requestWindow":4294967295}"#),
            (500, 512)
        );
        assert_eq!(
            load(r#"{"connections":300,"requestWindow":256}"#),
            (300, 256)
        );
        load(r#"{"downloadLimit":4294967295}"#);
        assert_eq!(Prefs::load(&dir).download_limit, MAX_LIMIT);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_window_cant_move_the_download_folder() {
        let now = Prefs {
            download_dir: "D:/Mine".into(),
            first_torrent: "abc".into(),
            ..Prefs::default()
        };
        let sent = Prefs {
            download_dir: "C:/Windows".into(),
            first_torrent: String::new(),
            connections: 9999,
            upload_limit: 50,
            ..now.clone()
        };
        let prefs = sent.sent_by_window(&now);
        assert_eq!(prefs.download_dir, "D:/Mine");
        assert_eq!(prefs.first_torrent, "abc");
        assert_eq!((prefs.connections, prefs.upload_limit), (500, 50));
    }

    #[test]
    fn restoring_keeps_what_is_yours() {
        let mine = Prefs {
            language: "ar".into(),
            download_dir: "D:/Mine".into(),
            sub_glossary: "Aurora".into(),
            handlers_set_up: true,
            connections: 400,
            upload_limit: 50,
            trackers: vec!["udp://tracker.example:1".into()],
            ..Prefs::default()
        };
        let restored = mine.restored();
        assert_eq!(restored.language, "ar");
        assert_eq!(restored.download_dir, "D:/Mine");
        assert_eq!(restored.sub_glossary, "Aurora");
        assert!(restored.handlers_set_up);
        assert_eq!((restored.connections, restored.upload_limit), (128, 0));
        assert!(restored.trackers.is_empty());
    }
}
