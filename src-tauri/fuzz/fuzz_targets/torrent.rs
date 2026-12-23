//! .torrent files: every file in one is saved inside the download folder
#![no_main]

use std::path::Path;

use librqbit::{safe_info, safe_path::safe_relative_path};
use librqbit_core::torrent_metainfo::torrent_from_bytes;

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| {
    let Ok(torrent) = torrent_from_bytes(bytes) else {
        return;
    };
    let Ok(info) = safe_info::validate(torrent.info.data) else {
        return;
    };
    let folder = Path::new("downloads");
    // What the engine calculates when it adds a torrent
    let lengths = info.lengths();
    let last = lengths.last_piece_id();
    assert!(lengths.total_chunks() >= lengths.total_pieces());
    assert!(lengths.piece_length(last) > 0);
    assert!(info.info().get_hash(last.get()).is_some());
    lengths.iter_chunk_infos(last).take(1000).for_each(drop);
    for file in info.iter_file_details_ext().take(1000) {
        assert!(file.offset + file.details.len <= lengths.total_length());
        assert!(file.pieces.end <= lengths.total_pieces());
        let file = file.details;
        if let Ok(path) = safe_relative_path(file.filename.iter_components()) {
            let saved = folder.join(&path);
            assert!(saved.starts_with(folder) && saved != folder, "{path:?}");
            assert!(!path.to_string_lossy().contains([':', '\0']), "{path:?}");
        }
    }
});
