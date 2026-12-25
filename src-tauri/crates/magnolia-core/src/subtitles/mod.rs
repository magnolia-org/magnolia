//! subtitles from the internet. extensions find them, `ranking` puts those that fit the video
//! first, `downloads` fetches them without the ads `ads` finds, and `sync` moves them to where people
//! speak.

mod ads;
mod cues;
mod downloads;
mod ranking;
pub mod sync;

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::net::MEGABYTE;
use crate::search::magnet;
use crate::tracking::EpisodeTorrent;
use crate::Core;
pub use downloads::SubtitleDownloads;
#[cfg(test)]
pub(crate) use ranking::rank;
pub use ranking::RankedSubtitle;

pub(crate) const MAX_SUBTITLE_BYTES: usize = 16 * MEGABYTE;
pub(crate) const SUBTITLE_EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt", "sub"];

/// the movie or episode to find subtitles for. scripts get it as their `ctx`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SubtitleRequest {
    pub tmdb_id: String,
    pub imdb_id: Option<String>,
    /// only shows have one
    pub tvdb_id: Option<u32>,
    /// "movie" or "tv"
    pub media_type: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    /// the episode's own id, which is right even where imdb counts seasons differently
    pub episode_imdb_id: Option<String>,
    /// codes such as "en" or "pt-BR", the preferred one first
    pub languages: Vec<String>,
    /// what is known about the video's name, the most precise first
    pub release_names: Vec<String>,
}

/// what an extension found.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Subtitle {
    pub url: String,
    /// a name or a code, depending on the source
    pub language: String,
    pub lang: String,
    /// the name the extension gives its source
    pub source: String,
    pub is_hearing_impaired: bool,
    /// only translates the foreign parts
    pub is_forced: bool,
    pub is_machine_translated: bool,
    /// from someone the site trusts
    pub is_trusted: bool,
    pub release_name: Option<String>,
    /// what the video was ripped from, such as "BluRay", when the release name doesn't say
    pub video_source: Option<String>,
    pub downloads: u64,
    /// from 1 to 10, none without votes
    pub rating: Option<f64>,
    /// how many people rated it, when the source says
    pub votes: Option<u32>,
    /// the text encoding, such as "CP1252"
    pub encoding: Option<String>,
}

impl Core {
    /// asks the subtitle extensions and ranks what they find. `torrent` is what the video plays from.
    pub async fn find_subtitles(
        &self,
        mut request: SubtitleRequest,
        torrent: Option<EpisodeTorrent>,
        automatic: bool,
    ) -> Vec<RankedSubtitle> {
        if let Some(torrent) = torrent {
            let file = self.torrents.known_file_name(&torrent.magnet_link, torrent.file_index);
            let downloaded = || self.downloads.original_name(&torrent);
            let names = [file.or_else(downloaded), magnet::display_name(&torrent.magnet_link)];
            request.release_names = names.into_iter().flatten().collect();
        }
        let found = self.extensions.fetch_subtitles(request.clone(), automatic).await;
        ranking::rank(found, &request)
    }
}

/// which kind of subtitle file a name belongs to, none when it isn't one.
pub(crate) fn subtitle_extension(name: &str) -> Option<&'static str> {
    let extension = Path::new(name).extension()?;
    SUBTITLE_EXTENSIONS.iter().find(|known| extension.eq_ignore_ascii_case(known)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_are_known_by_their_extension() {
        assert_eq!(subtitle_extension("Show.S01E01.SRT"), Some("srt"));
        assert_eq!(subtitle_extension("https://example.com/a.ass"), Some("ass"));
        assert_eq!(subtitle_extension("readme.txt"), None);
        assert_eq!(subtitle_extension("srt"), None);
    }
}
