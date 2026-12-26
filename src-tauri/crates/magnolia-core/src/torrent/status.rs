//! how a stream is doing.

use anyhow::{Context, Result};
use librqbit::file_info::FileInfo;
use librqbit::{ManagedTorrent, TorrentStatsState};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;

use super::cancellation::SessionFile;
use super::TorrentManager;

/// opening the video with less than this makes it stall right away.
const MIN_BUFFER_BYTES: u64 = 2 * 1024 * 1024;

/// a stream that is being prepared.
#[derive(Debug, Clone, Serialize)]
pub struct StreamStatus {
    /// set once the player can open the stream
    pub url: Option<String>,
    pub peers: usize,
    /// bytes per second
    pub download_speed: u64,
}

/// live numbers of the stream being played.
#[derive(Debug, Clone, Serialize)]
pub struct StreamStats {
    /// bytes per second
    pub download_speed: u64,
    pub upload_speed: u64,
    /// bytes since the torrent started
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    /// verified bytes of the played file
    pub file_bytes: u64,
    pub file_size: u64,
    pub peers: usize,
    pub peers_connecting: usize,
    pub peers_seen: usize,
    pub piece_size: u64,
}

impl TorrentManager {
    pub async fn stream_status(&self, handle_id: usize, file_index: usize) -> Result<StreamStatus> {
        let (session_id, prefetch, resume_point) = {
            let known = self.known.lock().unwrap();
            let stream = known.get(handle_id).and_then(|torrent| torrent.stream.as_ref());
            let stream = stream.context("the torrent hasn't been started yet")?;
            (stream.session_id, stream.prefetch.clone(), stream.resume_point.clone())
        };
        let torrent = self.session_torrent(session_id)?;
        let stats = torrent.stats();

        // opening a stream reconnects peers and waits while files are checked, so it is only tried
        // once everything else is ready
        let is_checking = matches!(stats.state, TorrentStatsState::Initializing { .. });
        let is_ready = stats.finished
            || (!is_checking
                && stats.progress_bytes > MIN_BUFFER_BYTES
                && prefetch.is_done()
                && resume_point.is_none_or(|point| point.is_ready())
                && torrent.stream(file_index).await.is_ok());
        let live = stats.live.as_ref();
        Ok(StreamStatus {
            url: is_ready.then(|| self.server.url(SessionFile { session_id, file_index })),
            peers: live.map_or(0, |live| live.snapshot.peer_stats.live as usize),
            download_speed: live.map_or(0, |live| live.download_speed.as_bytes()),
        })
    }

    pub fn stream_stats(&self, handle_id: usize, file_index: usize) -> Result<StreamStats> {
        let torrent = self.streamed_torrent(handle_id)?;
        let (file_size, piece_size) = with_file(&torrent, file_index, |file, piece_size| (file.len, piece_size))?;
        let stats = torrent.stats();
        let live = stats.live.as_ref();
        let peers = live.map(|live| &live.snapshot.peer_stats);
        Ok(StreamStats {
            download_speed: live.map_or(0, |live| live.download_speed.as_bytes()),
            upload_speed: live.map_or(0, |live| live.upload_speed.as_bytes()),
            downloaded_bytes: live.map_or(0, |live| live.snapshot.fetched_bytes),
            uploaded_bytes: stats.uploaded_bytes,
            file_bytes: stats.file_progress.get(file_index).copied().unwrap_or(0).min(file_size),
            file_size,
            peers: peers.map_or(0, |peers| peers.live as usize),
            peers_connecting: peers.map_or(0, |peers| peers.connecting as usize),
            peers_seen: peers.map_or(0, |peers| peers.seen as usize),
            piece_size,
        })
    }

    /// why the torrent stopped for good, such as a full disk.
    pub fn stream_error(&self, handle_id: usize) -> Option<String> {
        self.streamed_torrent(handle_id).ok()?.stats().error
    }

    /// the parts of a video that are downloaded, each as its start and end from 0 to 1. they are
    /// shares of its length, not of the file. empty until the file says which byte is when.
    pub async fn playable_ranges(&self, handle_id: usize, file_index: usize) -> Result<Vec<(f64, f64)>> {
        let torrent = self.streamed_torrent(handle_id)?;
        let size = with_file(&torrent, file_index, |file, _| file.len)?;
        let parts = downloaded_parts(&torrent, file_index)?;
        if parts == [(0, size)] {
            return Ok(vec![(0.0, 1.0)]);
        }
        let index = self.time_indexes.get(&torrent, SessionFile { session_id: torrent.id(), file_index }).await;
        Ok(index.map(|index| index.playable(&parts)).unwrap_or_default())
    }

    fn streamed_torrent(&self, handle_id: usize) -> Result<Arc<ManagedTorrent>> {
        let known = self.known.lock().unwrap();
        let stream = known.get(handle_id).and_then(|torrent| torrent.stream.as_ref());
        self.session_torrent(stream.context("the torrent hasn't been started yet")?.session_id)
    }
}

/// reads something from a file's details and the torrent's piece size.
pub(super) fn with_file<T>(torrent: &ManagedTorrent, file_index: usize, read: impl Fn(&FileInfo, u64) -> T) -> Result<T> {
    torrent
        .with_metadata(|metadata| {
            let piece_size = metadata.lengths().default_piece_length() as u64;
            metadata.file_infos.get(file_index).map(|file| read(file, piece_size))
        })?
        .context("the torrent has no such file")
}

/// where a file of the torrent is on the disk.
pub(super) fn file_path(torrent: &ManagedTorrent, file_index: usize) -> Result<PathBuf> {
    let path = torrent.with_metadata(|metadata| {
        let file = metadata.file_infos.get(file_index)?;
        Some(torrent.output_folder().join(&file.relative_filename))
    })?;
    path.context("the file is gone")
}

/// the byte ranges of a file that are on the disk.
pub(super) fn downloaded_parts(torrent: &ManagedTorrent, file_index: usize) -> Result<Vec<(u64, u64)>> {
    let (offset, size, piece_size) =
        with_file(torrent, file_index, |file, piece_size| (file.offset_in_torrent, file.len, piece_size))?;
    torrent.with_have_pieces(|pieces| {
        let pieces = pieces.as_slice();
        let has_piece = |index: u64| pieces.get(index as usize).is_some_and(|bit| *bit);
        downloaded_bytes(offset, size, piece_size, has_piece)
    })
}

/// byte ranges inside a file that are covered by downloaded pieces. pieces ignore where files
/// start and end, so the outer ones are cut to the file.
fn downloaded_bytes(offset: u64, size: u64, piece_size: u64, has_piece: impl Fn(u64) -> bool) -> Vec<(u64, u64)> {
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    if size == 0 {
        return ranges;
    }
    let pieces = offset / piece_size..=(offset + size - 1) / piece_size;
    for piece in pieces.filter(|piece| has_piece(*piece)) {
        let start = (piece * piece_size).max(offset) - offset;
        let end = ((piece + 1) * piece_size).min(offset + size) - offset;
        match ranges.last_mut() {
            Some(last) if last.1 == start => last.1 = end,
            _ => ranges.push((start, end)),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_pieces_join_and_stay_inside_the_file() {
        // a file from byte 15 to 45 in pieces of 10
        let ranges = |have: &'static [u64]| downloaded_bytes(15, 30, 10, |piece| have.contains(&piece));
        assert_eq!(ranges(&[0, 1, 2, 4, 5]), vec![(0, 15), (25, 30)]);
        assert_eq!(ranges(&[1, 2, 3, 4]), vec![(0, 30)]);
        assert_eq!(ranges(&[0, 5]), vec![]);
        assert_eq!(downloaded_bytes(15, 0, 10, |_| true), vec![]);
    }
}
