//! .torrent files: every file in one is saved inside the download folder
#![no_main]

use std::path::Path;

use librqbit::safe_path::safe_relative_path;
use librqbit_core::torrent_metainfo::torrent_from_bytes;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| {
    let Ok(torrent) = torrent_from_bytes(bytes) else {
        return;
    };
    let Ok(info) = torrent.info.data.validate() else {
        return;
    };
    let folder = Path::new("downloads");
    for file in info.iter_file_details().take(1000) {
        if let Ok(path) = safe_relative_path(file.filename.iter_components()) {
            let saved = folder.join(&path);
            assert!(saved.starts_with(folder) && saved != folder, "{path:?}");
            assert!(!path.to_string_lossy().contains([':', '\0']), "{path:?}");
        }
    }
});
