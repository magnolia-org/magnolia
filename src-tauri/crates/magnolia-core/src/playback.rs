//! deciding what to play, from which torrent file, and where to start.

use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};

use crate::downloads::{download_id, Download, DownloadState};
use crate::extensions::debrid::DebridTorrent;
use crate::extensions::LoadedExtension;
use crate::files::{self, MediaFile};
use crate::search::{parse_release, ranking};
use crate::settings::BUILTIN_CLIENT;
use crate::tracking::{EpisodeTorrent, Selection};
use crate::watch_state;
use crate::Core;

/// the video files of a torrent. `handle_id` is the local torrent handle, or
/// none when a debrid service will stream it instead.
#[derive(Debug, Clone, Serialize)]
pub struct TorrentFiles {
    pub handle_id: Option<usize>,
    pub files: Vec<MediaFile>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackRequest {
    pub media_id: u32,
    pub media_type: String,
    #[serde(default)]
    pub season: Option<u32>,
    #[serde(default)]
    pub episode: Option<u32>,
    pub magnet_link: String,
    pub file_index: usize,
    /// a handle from an earlier `torrent_files` call, reused instead of adding the torrent again
    #[serde(default)]
    pub handle_id: Option<usize>,
}

/// the torrent picked for one episode.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodePick {
    pub season: u32,
    pub episode: u32,
    pub magnet_link: String,
}

/// how many torrents are looked up at the same time when each episode has its own.
const TORRENTS_AT_ONCE: usize = 4;

/// everything the player needs to start.
#[derive(Debug, Clone, Serialize)]
pub struct PlaybackPlan {
    pub handle_id: Option<usize>,
    pub file_index: usize,
    pub magnet_link: String,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub initial_timestamp: f64,
    /// where a finished download plays from. nothing else is needed then
    pub saved_file_url: Option<String>,
}

fn select(season: u32, episode: u32, magnet_link: &str, file: &MediaFile) -> Selection {
    let torrent = EpisodeTorrent {
        magnet_link: magnet_link.to_string(),
        file_index: file.index,
        // debrid services may not know it
        size: Some(file.size).filter(|size| *size > 0),
    };
    Selection { season, episode, torrent }
}

fn tracking_slot(media_type: &str, season: Option<u32>, episode: Option<u32>) -> (u32, u32) {
    // movies are tracked as season 0, episode 0
    if media_type == "movie" {
        (0, 0)
    } else {
        (season.unwrap_or(0), episode.unwrap_or(0))
    }
}

impl Core {
    /// the debrid extension chosen as streaming client, or none for the built-in torrent pipeline.
    pub fn streaming_client(&self) -> Option<LoadedExtension> {
        let client_id = self.settings.get().streaming_client;
        if client_id == BUILTIN_CLIENT {
            return None;
        }
        let client = self.extensions.enabled_debrid(&client_id);
        if client.is_none() {
            log::warn!("streaming client '{client_id}' unavailable, falling back to built-in");
        }
        client
    }

    /// lists the video files of a magnet, through the debrid client when one is
    /// active, otherwise by resolving its metadata with librqbit.
    pub async fn torrent_files(
        &self,
        magnet_link: &str,
        season: Option<u32>,
        episode: Option<u32>,
        media_type: Option<String>,
    ) -> Result<TorrentFiles, String> {
        if let Some(debrid) = self.streaming_client() {
            let torrent = DebridTorrent { magnet: magnet_link.to_string(), season, episode, media_type };
            let mut files = self.extensions.list_debrid_files(&debrid.id, torrent).await?;
            files.retain(|file| files::is_video_file(&file.name));
            return Ok(TorrentFiles { handle_id: None, files });
        }

        let handle_id = self.torrents.add(magnet_link).await.map_err(|e| format!("{e:#}"))?;
        let files = self.torrents.video_files(handle_id).map_err(|e| e.to_string())?;
        Ok(TorrentFiles {
            handle_id: Some(handle_id),
            files,
        })
    }

    /// finds the requested episode in a torrent and remembers it. for season
    /// packs every other numbered episode is remembered too. none means the
    /// user has to pick the file by hand.
    pub async fn auto_assign_files(
        &self,
        show_id: u32,
        media_type: &str,
        season: u32,
        episode: u32,
        magnet_link: &str,
        files: &[MediaFile],
    ) -> Option<MediaFile> {
        let mut videos: Vec<MediaFile> = files.iter().filter(|f| files::is_video_file(&f.name)).cloned().collect();
        if videos.len() > 1 {
            videos.retain(|f| !files::is_extra(&f.name));
        }

        // anime files follow anilist's numbering, and one file can hold several tmdb episodes
        let numbering = self.anime_db.numbering(show_id).filter(|_| media_type == "tv");
        if let Some(numbering) = numbering {
            if let Some(matched) = self
                .auto_assign_anime_files(show_id, season, episode, magnet_link, &videos, &numbering)
                .await
            {
                return Some(matched);
            }
            if numbering.split_seasons().contains_key(&season) {
                // the file with this number holds another episode, as releases don't count the parts
                return None;
            }
        }

        let matched = videos.get(files::find_episode_file(&videos, season, episode)?)?.clone();

        let mut selections = Vec::new();
        if media_type != "movie" {
            selections.extend(videos.iter().filter(|f| f.index != matched.index).filter_map(|f| {
                let (season, episode) = files::parse_episode_number(&f.name, season)?;
                Some(select(season, episode, magnet_link, f))
            }));
        }
        // last, so no other file numbered like it takes its place
        selections.push(select(season, episode, magnet_link, &matched));
        log::info!("auto-assigned {} episodes", selections.len());
        self.selections.save(show_id, selections);

        Some(matched)
    }

    /// finds and remembers the file of each episode in the torrent picked for it. returns how many
    /// were found.
    pub async fn assign_episode_torrents(&self, show_id: u32, media_type: &str, picks: Vec<EpisodePick>) -> usize {
        let assign = |pick: EpisodePick| async move {
            let EpisodePick { season, episode, magnet_link } = pick;
            let media = Some(media_type.to_string());
            let torrent = self.torrent_files(&magnet_link, Some(season), Some(episode), media).await;
            let files = torrent.inspect_err(|e| log::warn!("no files for s{season}e{episode}: {e}")).ok()?.files;
            self.auto_assign_files(show_id, media_type, season, episode, &magnet_link, &files).await
        };
        let assigned = stream::iter(picks).map(assign).buffer_unordered(TORRENTS_AT_ONCE);
        assigned.filter(|file| std::future::ready(file.is_some())).count().await
    }

    /// `auto_assign_files` in anilist's numbering: a file named "- 13" holds every tmdb
    /// episode mapped to anilist episode 13. none when no file matches the requested one.
    async fn auto_assign_anime_files(
        &self,
        show_id: u32,
        season: u32,
        episode: u32,
        magnet_link: &str,
        videos: &[MediaFile],
        numbering: &crate::anime::ShowNumbering,
    ) -> Option<MediaFile> {
        let wanted = numbering.get(season, episode)?;
        let releases: Vec<_> = videos.iter().map(|f| parse_release(&f.name)).collect();
        let layout = self.anime_layout(show_id, numbering).await.unwrap_or_default().for_files(&releases);
        let holds = |i: usize, m: &crate::anime::MappedEpisode| {
            let file = &videos[i];
            ranking::anime_match(&releases[i], &file.name, &m.anime, (m.season, m.episode), &layout)
                == ranking::MatchKind::Exact
        };
        let matched = match videos {
            [only] => only.clone(),
            _ => videos[(0..videos.len()).find(|i| holds(*i, wanted))?].clone(),
        };

        let mut selections: Vec<Selection> = numbering
            .group(season, episode)
            .into_iter()
            .map(|(season, episode)| select(season, episode, magnet_link, &matched))
            .collect();
        if videos.len() > 1 {
            for (i, file) in videos.iter().enumerate().filter(|(_, f)| f.index != matched.index) {
                let held = numbering.episodes.iter().filter(|m| holds(i, m));
                selections.extend(held.map(|m| select(m.season, m.episode, magnet_link, file)));
            }
        }
        log::info!("auto-assigned {} tmdb episodes by anime numbering", selections.len());
        self.selections.save(show_id, selections);
        Some(matched)
    }

    /// readies a chosen torrent file for the player. if the torrent can't be
    /// added its saved selection is dropped, so the next play asks for a new source.
    pub async fn prepare_playback(&self, req: PlaybackRequest) -> Result<PlaybackPlan, String> {
        let is_movie = req.media_type == "movie";
        let (season, episode) = if is_movie { (None, None) } else { (req.season, req.episode) };
        // a split anime episode plays, resumes and records as the first tmdb episode of its file
        let (season, episode) = match (season, episode) {
            (Some(s), Some(e)) => {
                let first = self.episode_group(req.media_id, &req.media_type, s, e)[0];
                (Some(first.0), Some(first.1))
            }
            other => other,
        };

        let progress = self.watch_progress.get_entry(req.media_id, &req.media_type);
        let mut plan = PlaybackPlan {
            handle_id: None,
            file_index: req.file_index,
            magnet_link: req.magnet_link.clone(),
            season,
            episode,
            initial_timestamp: watch_state::initial_timestamp(progress.as_ref(), is_movie, season, episode),
            saved_file_url: None,
        };

        let download = self
            .find_download(req.media_id, &req.media_type, season, episode)
            .filter(|download| download.magnet_link == req.magnet_link && download.file_index == req.file_index);
        if let Some(file) = download.as_ref().and_then(|download| self.downloads.finished_file(download)) {
            plan.saved_file_url = Some(self.torrents.saved_file_url(file));
            return Ok(plan);
        }
        // one that is still downloading plays from what is there, whatever client streams the rest
        let is_downloading = download.is_some_and(|download| download.client.is_none());

        plan.handle_id = match req.handle_id {
            Some(id) => Some(id),
            // a debrid client streams remotely from the magnet, so it needs no local handle
            None if !is_downloading && self.streaming_client().is_some() => None,
            None => match self.torrents.add(&req.magnet_link).await {
                Ok(id) => Some(id),
                Err(e) => {
                    if let (Some(s), Some(ep)) = (season, episode) {
                        self.selections.remove(req.media_id, s, ep);
                    }
                    return Err(e.to_string());
                }
            },
        };

        // the player opens and prepares the stream next; starting the file now saves that wait
        if plan.handle_id.is_some() {
            self.warm_torrent(req.magnet_link, req.file_index);
        }

        Ok(plan)
    }

    fn find_download(&self, media_id: u32, media_type: &str, season: Option<u32>, episode: Option<u32>) -> Option<Download> {
        let (season, episode) = tracking_slot(media_type, season, episode);
        let (season, episode) = self.episode_group(media_id, media_type, season, episode)[0];
        let download = self.downloads.find(&download_id(media_id, media_type, season, episode))?;
        (download.state != DownloadState::Unsourced).then_some(download)
    }

    /// the file an episode (or movie) plays from: its download, or else the torrent picked for it.
    fn remembered_file(
        &self,
        media_id: u32,
        media_type: &str,
        season: Option<u32>,
        episode: Option<u32>,
    ) -> Option<EpisodeTorrent> {
        if let Some(download) = self.find_download(media_id, media_type, season, episode) {
            return Some(EpisodeTorrent { magnet_link: download.magnet_link, file_index: download.file_index, size: None });
        }
        let (season, episode) = tracking_slot(media_type, season, episode);
        self.selections.get(media_id, season, episode)
    }

    /// starts the remembered torrent file of an episode (or movie) that is likely to be
    /// played soon, like the one the details view offers to resume, so play finds its peers
    /// connected and its start downloaded. nothing happens when no torrent was picked for it.
    pub async fn warm_up_playback(&self, media_id: u32, media_type: &str, season: Option<u32>, episode: Option<u32>) {
        let is_downloaded =
            self.find_download(media_id, media_type, season, episode).is_some_and(|download| download.is_done());
        if is_downloaded || self.streaming_client().is_some() {
            return;
        }
        if let Some(saved) = self.remembered_file(media_id, media_type, season, episode) {
            self.warm_torrent(saved.magnet_link, saved.file_index);
        }
    }

    fn warm_torrent(&self, magnet_link: String, file_index: usize) {
        let torrents = self.torrents.clone();
        tokio::spawn(async move {
            if let Err(e) = torrents.warm(&magnet_link, file_index).await {
                log::warn!("warming the torrent failed: {e:#}");
            }
        });
    }

    /// plays an episode (or movie) straight from its download or its remembered torrent file.
    /// none when nothing was picked for it yet.
    pub async fn prepare_saved_playback(
        &self,
        media_id: u32,
        media_type: &str,
        season: Option<u32>,
        episode: Option<u32>,
    ) -> Result<Option<PlaybackPlan>, String> {
        let Some(saved) = self.remembered_file(media_id, media_type, season, episode) else {
            return Ok(None);
        };
        self.prepare_playback(PlaybackRequest {
            media_id,
            media_type: media_type.to_string(),
            season,
            episode,
            magnet_link: saved.magnet_link,
            file_index: saved.file_index,
            handle_id: None,
        })
        .await
        .map(Some)
    }

    /// continues a title from its saved progress without opening its details.
    /// none when the details view has to decide, e.g. a finished episode means
    /// the next one is up and only the details know the season layout.
    pub async fn plan_quick_play(&self, media_id: u32, media_type: &str) -> Result<Option<PlaybackPlan>, String> {
        if media_type == "movie" {
            return self.prepare_saved_playback(media_id, media_type, None, None).await;
        }
        let progress = self.watch_progress.get_entry(media_id, media_type);
        if progress.as_ref().is_some_and(|p| p.is_watched()) {
            return Ok(None);
        }
        let (season, episode) = progress.and_then(|p| p.episode()).unwrap_or((1, 1));
        self.prepare_saved_playback(media_id, media_type, Some(season), Some(episode)).await
    }
}
