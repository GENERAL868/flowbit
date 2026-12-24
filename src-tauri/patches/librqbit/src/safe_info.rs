//! Flowbit patch (new file, not part of librqbit 9.0.1): refuses torrents whose sizes
//! make no sense, before librqbit calculates with them.
//!
//! librqbit-core divides by the piece length and counts pieces in 32 bits without
//! checking. A torrent with a piece length of 0, as a .torrent file or from the peers of
//! a magnet link, stopped the whole app.

use std::ops::Range;

use anyhow::{Context, ensure};
use librqbit_core::{
    constants::CHUNK_SIZE,
    torrent_metainfo::{TorrentMetaV1Info, ValidatedTorrentMetaV1Info},
};

/// Where a piece of the torrent's description is in it, when a peer asks for one. None when
/// there's no such piece.
pub fn metadata_piece(piece: u32, size: usize) -> Option<Range<usize>> {
    let start = (piece as usize).checked_mul(CHUNK_SIZE as usize)?;
    (start < size).then(|| start..size.min(start + CHUNK_SIZE as usize))
}

/// Use this instead of `TorrentMetaV1Info::validate`
pub fn validate<B: AsRef<[u8]>>(
    info: TorrentMetaV1Info<B>,
) -> anyhow::Result<ValidatedTorrentMetaV1Info<B>> {
    ensure!(info.piece_length > 0, "the torrent's piece length is 0");
    let files = info.files.iter().flatten().map(|f| f.length);
    let total = info
        .length
        .into_iter()
        .chain(files)
        .try_fold(0u64, u64::checked_add)
        .context("the torrent's size is impossible")?;
    let pieces = total.div_ceil(info.piece_length.into());
    ensure!(
        info.pieces.as_ref().len() as u64 == pieces.saturating_mul(20),
        "the torrent's size doesn't match its pieces"
    );
    let chunks = pieces.saturating_mul(info.piece_length.div_ceil(CHUNK_SIZE).into());
    ensure!(chunks < u32::MAX.into(), "the torrent has too many pieces");
    Ok(info.validate()?)
}
