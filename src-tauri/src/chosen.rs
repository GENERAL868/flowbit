//! Files and folders the user chose: dropped on the window, or picked in a dialog. The window
//! gets their paths and sends them back later, for example once sharing is confirmed. Only
//! these are accepted then, so the window can't be made to share or read anything else.

use std::{collections::HashSet, path::Path, sync::Mutex};

#[derive(Default)]
pub struct Chosen(Mutex<HashSet<String>>);

impl Chosen {
    /// Returns the path as the window gets it
    pub fn add(&self, path: &Path) -> String {
        let path = path.to_string_lossy().into_owned();
        self.0.lock().unwrap().insert(path.clone());
        path
    }

    pub fn check(&self, path: &str) -> anyhow::Result<()> {
        let chosen = self.0.lock().unwrap().contains(path);
        anyhow::ensure!(chosen, "this file wasn't chosen in Flowbit");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_chosen_is_accepted() {
        let chosen = Chosen::default();
        assert!(chosen.check("").is_err());
        let path = chosen.add(Path::new("D:/films/a.mkv"));
        assert!(chosen.check(&path).is_ok());
        for other in [
            "D:/films",
            "D:/films/",
            "D:/films/a.mkv/..",
            "D:/films/b.mkv",
        ] {
            assert!(chosen.check(other).is_err(), "{other}");
        }
    }
}
