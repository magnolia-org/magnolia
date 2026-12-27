//! magnolia's backend: torrent streaming, tracker search, extensions and watch
//! tracking. nothing here depends on the ui layer; the desktop app wraps it in commands.

pub mod anime;
mod dates;
pub mod downloads;
pub mod extensions;
pub mod files;
pub mod my_list;
pub mod net;
pub mod playback;
pub mod search;
pub mod settings;
mod storage;
pub mod subtitle_packs;
pub mod subtitles;
pub mod torrent;
pub mod track_preferences;
pub mod tracking;
pub mod watch_history;
pub mod watch_progress;
pub mod watch_state;
pub mod watching;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anime::{AnimeDb, AnimeList};
use downloads::Downloads;
use extensions::ExtensionManager;
use my_list::MyListManager;
use search::SearchService;
use settings::SettingsManager;
use subtitle_packs::SubtitlePackStore;
use subtitles::SubtitleDownloads;
use torrent::TorrentManager;
use track_preferences::TrackPreferencesManager;
use tracking::TrackingManager;
use watch_history::WatchHistoryManager;
use watch_progress::WatchProgressManager;

/// every backend service, rooted at one data directory.
pub struct Core {
    data_dir: PathBuf,
    pub settings: SettingsManager,
    pub selections: TrackingManager,
    pub watch_history: WatchHistoryManager,
    pub watch_progress: WatchProgressManager,
    pub my_list: MyListManager,
    pub track_preferences: TrackPreferencesManager,
    pub anime_list: AnimeList,
    pub anime_db: AnimeDb,
    pub extensions: Arc<ExtensionManager>,
    pub search: Arc<SearchService>,
    pub subtitle_packs: SubtitlePackStore,
    pub subtitle_downloads: SubtitleDownloads,
    pub torrents: Arc<TorrentManager>,
    pub downloads: Downloads,
}

impl Core {
    /// loads persisted state from `data_dir` and starts the torrent session and its
    /// local streaming server. must run inside a tokio runtime.
    pub async fn new(data_dir: PathBuf) -> anyhow::Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let torrents = Arc::new(TorrentManager::new(&data_dir).await?);
        let settings = SettingsManager::new(&data_dir);
        let downloads = Downloads::new(&data_dir);
        downloads.set_offline(settings.get().offline_mode);
        torrents.protect_unfinished(&downloads.unfinished_torrents());

        Ok(Self {
            settings,
            selections: TrackingManager::new(&data_dir),
            watch_history: WatchHistoryManager::new(&data_dir),
            watch_progress: WatchProgressManager::new(&data_dir),
            my_list: MyListManager::new(&data_dir),
            track_preferences: TrackPreferencesManager::new(&data_dir),
            anime_list: AnimeList::new(&data_dir),
            anime_db: AnimeDb::new(&data_dir),
            extensions: Arc::new(ExtensionManager::new(&data_dir)?),
            search: Arc::new(SearchService::new()),
            subtitle_packs: SubtitlePackStore::new(&data_dir),
            subtitle_downloads: SubtitleDownloads::new(&data_dir)?,
            torrents,
            downloads,
            data_dir,
        })
    }

    /// lets go of everything before the app closes. unfinished downloads continue the next time.
    pub async fn shut_down(&self) {
        self.downloads.save_progress();
        self.torrents.shut_down().await;
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// the anime list only covers tv ids, so anything else falls back to
    /// `search::looks_like_anime` on its genres and original language.
    pub fn is_anime(
        &self,
        tmdb_id: u32,
        media_type: Option<&str>,
        genre_ids: &[u32],
        original_language: Option<&str>,
    ) -> bool {
        if media_type != Some("movie") && self.anime_list.is_anime(tmdb_id) {
            return true;
        }
        search::looks_like_anime(genre_ids, original_language)
    }
}
