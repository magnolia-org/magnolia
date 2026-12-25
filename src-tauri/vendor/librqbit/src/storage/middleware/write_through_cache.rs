/*
A storage middleware that caches pieces in memory, so that subsequent reads (for checksumming) are
free.

An example, untested and unproven to be useful.
*/

use std::{
    num::NonZeroUsize,
    time::{Duration, Instant},
};

use anyhow::Context;
use librqbit_core::lengths::{Lengths, ValidPieceIndex};
use lru::LruCache;
use parking_lot::RwLock;

use crate::{
    FileInfos, ManagedTorrentShared,
    storage::{StorageFactory, StorageFactoryExt, TorrentStorage},
    torrent_state::TorrentMetadata,
};

#[derive(Clone, Copy)]
pub struct WriteThroughCacheStorageFactory<U> {
    max_cache_bytes: u64,
    underlying: U,
}

impl<U> WriteThroughCacheStorageFactory<U> {
    pub fn new(max_cache_bytes: u64, underlying: U) -> Self {
        Self {
            max_cache_bytes,
            underlying,
        }
    }
}

impl<U: StorageFactory + Clone> StorageFactory for WriteThroughCacheStorageFactory<U> {
    type Storage = WriteThroughCacheStorage<U::Storage>;

    fn create(
        &self,
        shared: &crate::ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<Self::Storage> {
        let pieces: usize = self
            .max_cache_bytes
            .div_ceil(metadata.info.lengths().default_piece_length() as u64)
            .try_into()?;
        // magnolia: a stream waits on a few pieces at once (the file's start, its index at
        // the end, the seek target), which should all fit even when one piece is 32 mb
        let pieces = NonZeroUsize::new(pieces.max(MIN_CACHED_PIECES)).context("bug: pieces == 0")?;
        let lru = RwLock::new(LruCache::new(pieces));
        Ok(WriteThroughCacheStorage {
            lru,
            underlying: self.underlying.create(shared, metadata)?,
            lengths: *metadata.info.lengths(),
            file_infos: metadata.file_infos.clone(),
        })
    }

    fn is_type_id(&self, type_id: std::any::TypeId) -> bool {
        self.underlying.is_type_id(type_id)
    }

    fn clone_box(&self) -> crate::storage::BoxStorageFactory {
        self.clone().boxed()
    }
}

const MIN_CACHED_PIECES: usize = 4;

// magnolia: a piece still being written keeps its place in a full cache this long after its
// last write. otherwise many pieces downloading at once keep evicting each other, and every
// chunk allocates and zeroes a whole piece again.
const BUSY_PIECE_GRACE: Duration = Duration::from_secs(2);

// magnolia: a cached piece and the byte ranges of it that were actually written. a piece
// evicted mid-download comes back zeroed, so reads only trust ranges recorded here.
struct CachedPiece {
    data: Box<[u8]>,
    // sorted, non-overlapping, non-adjacent [start, end) ranges
    written: Vec<(usize, usize)>,
    touched: Instant,
}

impl CachedPiece {
    fn is_complete(&self) -> bool {
        self.covers(0, self.data.len())
    }

    fn mark_written(&mut self, start: usize, end: usize) {
        let mut start = start;
        let mut end = end;
        // drop every range that overlaps or touches [start, end) and grow the new one over it
        self.written.retain(|&(s, e)| {
            if e < start || s > end {
                return true;
            }
            start = start.min(s);
            end = end.max(e);
            false
        });
        let at = self.written.partition_point(|&(s, _)| s < start);
        self.written.insert(at, (start, end));
    }

    fn covers(&self, start: usize, end: usize) -> bool {
        self.written.iter().any(|&(s, e)| s <= start && end <= e)
    }
}

pub struct WriteThroughCacheStorage<U> {
    lru: RwLock<LruCache<ValidPieceIndex, CachedPiece>>,
    lengths: Lengths,
    file_infos: FileInfos,
    underlying: U,
}

impl<U> WriteThroughCacheStorage<U> {
    // magnolia: the piece and the offset inside it for a position in a file
    fn locate(&self, file_id: usize, offset: u64) -> anyhow::Result<(ValidPieceIndex, usize)> {
        let file = self.file_infos.get(file_id).context("wrong file")?;
        let current = self
            .lengths
            .compute_current_piece(offset, file.offset_in_torrent)
            .context("wrong piece")?;
        Ok((current.id, current.piece_offset as usize))
    }
}

impl<U: TorrentStorage> TorrentStorage for WriteThroughCacheStorage<U> {
    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let (id, start) = self.locate(file_id, offset)?;
        let mut g = self.lru.write();
        let end = start + buf.len();
        if let Some(p) = g.get(&id)
            && p.covers(start, end)
        {
            let pbuf = p.data.get(start..end).context("bugged length")?;
            buf.copy_from_slice(pbuf);
            return Ok(());
        }
        drop(g);
        self.underlying.pread_exact(file_id, offset, buf)
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        // magnolia: the default vectored write passes its empty second slice too, positioned
        // at the end of the file, which is past the last piece
        if buf.is_empty() {
            return Ok(());
        }
        let (id, start) = self.locate(file_id, offset)?;
        let mut g = self.lru.write();
        if !g.contains(&id) {
            // a full cache only gives up a piece that is done or has gone quiet
            let has_room = g.len() < g.cap().get()
                || g.peek_lru()
                    .is_some_and(|(_, p)| p.is_complete() || p.touched.elapsed() > BUSY_PIECE_GRACE);
            if has_room {
                g.put(
                    id,
                    CachedPiece {
                        data: vec![0; self.lengths.piece_length(id) as usize].into_boxed_slice(),
                        written: Vec::new(),
                        touched: Instant::now(),
                    },
                );
            }
        }
        let end = start + buf.len();
        if let Some(piece) = g.get_mut(&id) {
            piece
                .data
                .get_mut(start..end)
                .context("bugged range")?
                .copy_from_slice(buf);
            piece.mark_written(start, end);
            piece.touched = Instant::now();
        }
        drop(g);
        self.underlying.pwrite_all(file_id, offset, buf)
    }

    fn remove_file(&self, file_id: usize, filename: &std::path::Path) -> anyhow::Result<()> {
        self.underlying.remove_file(file_id, filename)
    }

    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        self.underlying.ensure_file_length(file_id, length)
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        let replacement_cache = LruCache::new(NonZeroUsize::new(1).context("unreachable")?);
        let lru = std::mem::replace(&mut *self.lru.write(), replacement_cache);
        Ok(Box::new(WriteThroughCacheStorage {
            lru: RwLock::new(lru),
            underlying: self.underlying.take()?,
            lengths: self.lengths,
            file_infos: self.file_infos.clone(),
        }))
    }

    fn remove_directory_if_empty(&self, path: &std::path::Path) -> anyhow::Result<()> {
        self.underlying.remove_directory_if_empty(path)
    }

    fn init(
        &mut self,
        shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        self.underlying.init(shared, metadata)
    }

    fn on_piece_completed(&self, piece_index: ValidPieceIndex) -> anyhow::Result<()> {
        self.underlying.on_piece_completed(piece_index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::test_util::{
        NUM_PIECES, PIECE_LEN, Probe, assert_forwards_defaults, lengths,
    };

    #[test]
    fn test_the_defaulted_methods_reach_the_underlying_storage() {
        let storage = WriteThroughCacheStorage {
            lru: RwLock::new(LruCache::new(NonZeroUsize::new(1).unwrap())),
            lengths: lengths(),
            file_infos: vec![crate::file_info::FileInfo {
                relative_filename: "test.dat".into(),
                offset_in_torrent: 0,
                len: PIECE_LEN as u64 * NUM_PIECES as u64,
                piece_range: 0..NUM_PIECES,
                attrs: Default::default(),
            }],
            underlying: Probe::default(),
        };
        assert_forwards_defaults(&storage, &storage.underlying);
    }
}
