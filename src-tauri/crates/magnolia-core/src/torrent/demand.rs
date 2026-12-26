//! which files the torrents of the session should be downloading right now.

use std::collections::{HashMap, HashSet};

use super::cancellation::SessionFile;

/// everyone who wants files. a torrent nobody wants anything from is paused.
#[derive(Default)]
pub(super) struct Demand {
    pub playing: Option<SessionFile>,
    pub warm: Option<Warm>,
    pub warm_ups: u64,
    /// files downloaded to be kept, by info hash
    pub downloads: HashMap<String, HashSet<usize>>,
    /// info hashes of torrents with an incomplete download, also a paused one. their folders stay.
    pub unfinished: HashSet<String>,
    /// info hashes of torrents whose downloads are done or canceled, to delete once nobody watches
    pub leftovers: HashSet<String>,
    /// info hashes of torrents that nobody could claim yet, once for each time they are being opened
    pub opening: Vec<String>,
}

/// a file that was started before play was pressed.
pub(super) struct Warm {
    pub file: SessionFile,
    /// tells it apart from later ones
    pub number: u64,
}

impl Demand {
    pub fn files(&self, session_id: usize, info_hash: &str) -> HashSet<usize> {
        let watched = [self.warm.as_ref().map(|warm| warm.file), self.playing]
            .into_iter()
            .flatten()
            .find(|file| file.session_id == session_id);
        let mut files = self.downloads.get(info_hash).cloned().unwrap_or_default();
        files.extend(watched.map(|file| file.file_index));
        files
    }

    pub fn is_watched(&self, session_id: usize) -> bool {
        let is_this = |file: SessionFile| file.session_id == session_id;
        self.playing.is_some_and(is_this) || self.warm.as_ref().is_some_and(|warm| is_this(warm.file))
    }

    pub fn stop_opening(&mut self, info_hash: Option<String>) {
        if let Some(index) = self.opening.iter().position(|hash| Some(hash) == info_hash.as_ref()) {
            self.opening.swap_remove(index);
        }
    }

    /// nothing of these torrents plays anymore, since they left the session.
    pub fn forget(&mut self, session_ids: &[usize]) {
        self.playing.take_if(|file| session_ids.contains(&file.session_id));
        self.warm.take_if(|warm| session_ids.contains(&warm.file.session_id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_downloads_what_is_watched_and_kept() {
        let mut demand = Demand::default();
        demand.downloads.insert("pack".to_string(), HashSet::from([1, 2]));
        demand.playing = Some(SessionFile { session_id: 7, file_index: 5 });

        assert_eq!(demand.files(7, "pack"), HashSet::from([1, 2, 5]));
        assert_eq!(demand.files(8, "other"), HashSet::new());

        demand.forget(&[7]);
        assert_eq!(demand.files(7, "pack"), HashSet::from([1, 2]));
    }

    #[test]
    fn the_file_about_to_play_replaces_the_one_that_did() {
        let file = |file_index| SessionFile { session_id: 7, file_index };
        let mut demand = Demand { playing: Some(file(1)), ..Default::default() };
        demand.warm = Some(Warm { file: file(2), number: 1 });
        assert_eq!(demand.files(7, "pack"), HashSet::from([2]));
    }
}
