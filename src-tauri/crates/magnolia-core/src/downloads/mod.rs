//! movies and episodes downloaded to watch offline.
//!
//! `queue.rs` remembers what is downloaded, `runner.rs` does it once a second, and a finished file
//! ends up in the folder of its title, next to what `offline.rs` keeps to show the title with.

mod offline;
mod queue;
mod remote;
mod runner;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::{watch, Notify};

use crate::torrent::TorrentFile;
use crate::tracking::EpisodeTorrent;
use crate::watch_state::{episode_key, progress_key};
use crate::Core;
use offline::OfflineTitles;
pub use offline::{SavedImage, SavedTitle};
use queue::DownloadQueue;
use remote::RemoteDownload;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    /// downloading, or waiting for its turn
    Queued,
    Paused,
    Failed,
    Done,
    /// waits until the user picks a torrent for it
    Unsourced,
}

/// a movie or an episode. movies are season 0, episode 0.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    /// its key in the watch progress, such as "95-tv-S1-E2"
    pub id: String,
    pub media_id: u32,
    pub media_type: String,
    pub season: u32,
    pub episode: u32,
    /// the tmdb title as the page stores it
    pub media: Value,
    pub episode_name: Option<String>,
    pub magnet_link: String,
    pub file_index: usize,
    /// the debrid extension it comes from, none for the built-in client
    pub client: Option<String>,
    pub state: DownloadState,
    /// why it failed
    pub error: Option<String>,
    /// 0 until it is known
    pub size: u64,
    pub downloaded: u64,
    /// the finished file, inside the downloads folder
    pub file: Option<PathBuf>,
    /// what the file was called in the torrent, which tells what release it is
    #[serde(default)]
    pub original_name: Option<String>,
    /// it was watched, so it goes unless the user wants to keep it
    #[serde(default)]
    pub to_delete: bool,
    /// it was watched, and the episodes after it are still to be downloaded
    #[serde(default)]
    pub next_wanted: bool,
}

impl Download {
    /// none when a debrid service has it.
    pub(crate) fn torrent_file(&self) -> Option<TorrentFile> {
        let file = TorrentFile { magnet_link: self.magnet_link.clone(), file_index: self.file_index };
        (self.client.is_none() && self.state != DownloadState::Unsourced).then_some(file)
    }

    pub(crate) fn is_done(&self) -> bool {
        self.state == DownloadState::Done
    }

    /// whether it is there or on its way.
    pub(crate) fn is_under_way(&self) -> bool {
        !matches!(self.state, DownloadState::Failed | DownloadState::Unsourced)
    }

    fn title_id(&self) -> TitleId {
        TitleId { media_id: self.media_id, media_type: self.media_type.clone() }
    }

    fn folder(&self) -> String {
        progress_key(self.media_id, &self.media_type)
    }
}

pub(crate) fn download_id(media_id: u32, media_type: &str, season: u32, episode: u32) -> String {
    match media_type {
        "movie" => progress_key(media_id, media_type),
        _ => episode_key(media_id, media_type, season, episode),
    }
}

/// a download and how it is doing right now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DownloadStatus {
    pub id: String,
    pub media_id: u32,
    pub media_type: String,
    pub season: u32,
    pub episode: u32,
    pub media: Value,
    pub episode_name: Option<String>,
    pub state: DownloadState,
    pub error: Option<String>,
    pub size: u64,
    pub downloaded: u64,
    /// whether it is its turn
    pub active: bool,
    /// bytes per second
    pub speed: u64,
    /// none when it doesn't come from a torrent
    pub peers: Option<usize>,
    pub to_delete: bool,
    pub next_wanted: bool,
}

/// what the user wants to have offline.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRequest {
    pub media: Value,
    pub media_id: u32,
    pub media_type: String,
    pub episodes: Vec<RequestedEpisode>,
    /// torrents the user just picked for this. the ones episodes play from are not used otherwise
    #[serde(default)]
    pub picked_magnets: Vec<String>,
    /// nobody is there to pick. torrents the episodes play from are used if they are small enough,
    /// and episodes without one are listed for the user to pick one later
    #[serde(default)]
    pub unattended: bool,
}

/// a movie or show on tmdb.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TitleId {
    pub media_id: u32,
    pub media_type: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct RequestedEpisode {
    pub season: u32,
    pub episode: u32,
    pub name: Option<String>,
    /// the most bytes its file may have, none for any size
    pub max_size: Option<u64>,
}

impl RequestedEpisode {
    /// a file of unknown size may be too large, so it doesn't fit a limit.
    fn fits(&self, file: &EpisodeTorrent) -> bool {
        self.max_size.is_none_or(|max| file.size.is_some_and(|size| size <= max))
    }
}

pub struct Downloads {
    dir: PathBuf,
    queue: DownloadQueue,
    titles: OfflineTitles,
    live: Mutex<HashMap<String, LiveDownload>>,
    /// ends the pause between two rounds, or the wait for something to do
    changed: Notify,
    status: watch::Sender<Vec<DownloadStatus>>,
    /// a video that isn't a torrent plays
    streams_elsewhere: AtomicBool,
    /// there is no connection, or the user doesn't want to use it
    offline: AtomicBool,
}

/// what is only known while a download runs.
#[derive(Default)]
struct LiveDownload {
    active: bool,
    speed: runner::Speed,
    peers: Option<usize>,
    remote: Option<Arc<RemoteDownload>>,
}

impl Downloads {
    pub fn new(data_dir: &Path) -> Self {
        let dir = data_dir.join("downloads");
        let queue = DownloadQueue::open(data_dir.join("downloads.json"));
        queue.forget_missing_files(&dir);
        let downloads = Self {
            titles: OfflineTitles::new(dir.clone()),
            dir,
            queue,
            live: Mutex::default(),
            changed: Notify::new(),
            status: watch::Sender::default(),
            streams_elsewhere: AtomicBool::new(false),
            offline: AtomicBool::new(false),
        };
        downloads.publish();
        downloads
    }

    /// the newest state of every download, in the order they were added.
    pub fn watch(&self) -> watch::Receiver<Vec<DownloadStatus>> {
        self.status.subscribe()
    }

    pub fn list(&self) -> Vec<DownloadStatus> {
        self.status.borrow().clone()
    }

    pub fn pause(&self, ids: &[String]) {
        self.queue.pause(ids);
        self.wake();
    }

    /// also tries failed ones again.
    pub fn resume(&self, ids: &[String]) {
        self.queue.resume(ids);
        self.wake();
    }

    /// what is to happen with a download now that it was watched, or is being watched again.
    pub(crate) fn set_watched(&self, id: &str, to_delete: bool, next_wanted: bool) {
        self.queue.set_watched(id, to_delete, next_wanted);
        self.wake();
    }

    /// watched ones stay after all.
    pub fn keep(&self, ids: &[String]) {
        self.queue.keep(ids);
        self.wake();
    }

    /// the episodes after these were taken care of.
    pub fn forget_next(&self, ids: &[String]) {
        self.queue.forget_next(ids);
        self.wake();
    }

    /// cancels downloads and deletes finished ones.
    pub async fn remove(&self, ids: &[String]) {
        let removed = self.queue.remove(ids);
        for download in &removed {
            let live = self.live.lock().unwrap().remove(&download.id);
            if let Some(remote) = live.and_then(|live| live.remote) {
                remote.stop().await;
            }
            for file in [download.file.as_ref().map(|file| self.dir.join(file)), Some(self.partial_file(download))] {
                delete_file(file.as_deref()).await;
            }
        }
        for folder in removed.iter().map(Download::folder) {
            if self.queue.read(|all| all.iter().all(|download| download.folder() != folder)) {
                self.titles.remove(&folder).await;
            }
        }
        self.wake();
    }

    /// nothing downloads while offline. what was queued stays queued, and continues afterwards.
    pub fn set_offline(&self, offline: bool) {
        if self.offline.swap(offline, Ordering::Relaxed) == offline {
            return;
        }
        // attempts that failed for want of a connection don't count
        for live in self.live.lock().unwrap().values_mut() {
            live.speed = runner::Speed::default();
        }
        self.wake();
    }

    pub fn is_offline(&self) -> bool {
        self.offline.load(Ordering::Relaxed)
    }

    /// titles whose downloads can't be shown offline yet.
    pub fn unsaved_titles(&self) -> Vec<TitleId> {
        let is_unsaved = |downloads: &Vec<Download>| !self.titles.is_saved(&downloads[0].folder(), downloads);
        self.by_title().into_values().filter(is_unsaved).map(|downloads| downloads[0].title_id()).collect()
    }

    /// keeps what the page needs to show a title offline, until its last download is deleted.
    pub async fn save_title(&self, id: &TitleId, title: SavedTitle) -> std::io::Result<()> {
        let folder = progress_key(id.media_id, &id.media_type);
        self.titles.save(&folder, title, || self.by_title().contains_key(&folder)).await
    }

    /// gets the images of saved titles that aren't there yet, like after a lost connection.
    pub async fn complete_pictures(&self) {
        for (folder, downloads) in self.by_title() {
            self.titles.complete_pictures(&folder, &downloads, || !self.is_offline()).await;
        }
    }

    pub fn saved_title(&self, media_id: u32, media_type: &str) -> Option<SavedTitle> {
        self.titles.title(&progress_key(media_id, media_type))
    }

    /// an image of a downloaded title, by the name of its file on tmdb.
    pub fn saved_image(&self, path: &str) -> Option<SavedImage> {
        self.titles.image(path)
    }

    /// the downloads of each title, by its folder.
    fn by_title(&self) -> HashMap<String, Vec<Download>> {
        self.queue.read(|all| {
            let mut titles: HashMap<String, Vec<Download>> = HashMap::new();
            for download in all {
                titles.entry(download.folder()).or_default().push(download.clone());
            }
            titles
        })
    }

    /// has downloads slow down while a video streams that isn't a torrent.
    pub fn yield_to_stream(&self, streaming: bool) {
        self.streams_elsewhere.store(streaming, Ordering::Relaxed);
    }

    pub(crate) fn find(&self, id: &str) -> Option<Download> {
        self.queue.read(|all| all.iter().find(|download| download.id == id).cloned())
    }

    /// what the file of a finished download was called in its torrent.
    pub(crate) fn original_name(&self, torrent: &EpisodeTorrent) -> Option<String> {
        let is_torrent = |download: &&Download| {
            download.magnet_link == torrent.magnet_link && download.file_index == torrent.file_index
        };
        self.queue.read(|all| all.iter().find(is_torrent)?.original_name.clone())
    }

    /// where a finished download is, none once the user deleted it by hand.
    pub(crate) fn finished_file(&self, download: &Download) -> Option<PathBuf> {
        let path = self.dir.join(download.file.as_ref()?);
        path.is_file().then_some(path)
    }

    pub(crate) fn unfinished_torrents(&self) -> Vec<TorrentFile> {
        self.queue.read(|all| {
            all.iter().filter(|download| !download.is_done()).filter_map(Download::torrent_file).collect()
        })
    }

    /// keeps how far everything got for the next start.
    pub fn save_progress(&self) {
        self.queue.save();
    }

    fn create_folder(&self, download: &Download) {
        if let Err(e) = std::fs::create_dir_all(self.dir.join(download.folder())) {
            log::error!("failed to create the folder of a download: {e}");
        }
    }

    fn partial_file(&self, download: &Download) -> PathBuf {
        self.dir.join(download.folder()).join(format!("{}.part", download.id))
    }

    fn wake(&self) {
        self.publish();
        self.changed.notify_one();
    }

    fn publish(&self) {
        let live = self.live.lock().unwrap();
        let status = self.queue.read(|all| all.iter().map(|download| describe(download, live.get(&download.id))).collect());
        self.status.send_if_modified(|current| {
            let is_new = *current != status;
            *current = status;
            is_new
        });
    }
}

fn describe(download: &Download, live: Option<&LiveDownload>) -> DownloadStatus {
    let Download { id, media_id, media_type, season, episode, media, episode_name, state, error, size, downloaded, to_delete, next_wanted, .. } =
        download.clone();
    let live = live.filter(|_| state == DownloadState::Queued);
    DownloadStatus {
        id,
        media_id,
        media_type,
        season,
        episode,
        media,
        episode_name,
        state,
        error,
        size,
        downloaded,
        active: live.is_some_and(|live| live.active),
        speed: live.map_or(0, |live| live.speed.bytes_per_second()),
        peers: live.and_then(|live| live.peers),
        to_delete,
        next_wanted,
    }
}

async fn delete_file(path: Option<&Path>) {
    let Some(path) = path else { return };
    if let Err(e) = tokio::fs::remove_file(path).await {
        if e.kind() != std::io::ErrorKind::NotFound {
            log::warn!("failed to delete {}: {e}", path.display());
        }
    }
}

impl Core {
    /// downloads the episodes that have a torrent picked for it, and returns those that need one first.
    pub fn download(&self, request: DownloadRequest) -> Vec<RequestedEpisode> {
        let DownloadRequest { media, media_id, media_type, episodes, picked_magnets, unattended } = request;
        let client = self.streaming_client().map(|client| client.id);
        let mut missing = Vec::new();
        let mut added = Vec::new();
        for requested in episodes {
            // split anime episodes share a file, which is downloaded as the first of them
            let (season, episode) = match media_type.as_str() {
                "movie" => (0, 0),
                _ => self.episode_group(media_id, &media_type, requested.season, requested.episode)[0],
            };
            let id = download_id(media_id, &media_type, season, episode);
            let is_wanted = |file: &EpisodeTorrent| {
                (unattended && requested.fits(file))
                    || picked_magnets.contains(&file.magnet_link)
                    || self.downloads.find(&id).is_some_and(|known| known.is_under_way())
            };
            let picked = self.selections.get(media_id, season, episode).filter(is_wanted);
            if picked.is_none() {
                missing.push(requested.clone());
                if !unattended {
                    continue;
                }
            }
            let state = if picked.is_some() { DownloadState::Queued } else { DownloadState::Unsourced };
            let (magnet_link, file_index) = picked.map(|file| (file.magnet_link, file.file_index)).unwrap_or_default();
            added.push(Download {
                id,
                media_id,
                media_type: media_type.clone(),
                season,
                episode,
                media: media.clone(),
                episode_name: requested.name,
                magnet_link,
                file_index,
                client: client.clone(),
                state,
                error: None,
                size: 0,
                downloaded: 0,
                file: None,
                original_name: None,
                to_delete: false,
                next_wanted: false,
            });
        }
        if !added.is_empty() {
            self.downloads.create_folder(&added[0]);
            self.downloads.queue.add(added);
            self.downloads.wake();
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::tracking::{EpisodeTorrent, Selection};
    use serde_json::json;
    use std::time::Duration;

    const SINTEL: &str = "magnet:?xt=urn:btih:08ada5a7a6183aae1e09d831df6748d566095a10&dn=Sintel\
        &tr=udp%3A%2F%2Ftracker.opentrackr.org%3A1337&tr=udp%3A%2F%2Fexplodie.org%3A6969";

    async fn wait_until(what: &str, is_true: impl AsyncFn() -> bool) {
        for _ in 0..240 {
            if is_true().await {
                return;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        panic!("timed out: {what}");
    }

    #[tokio::test]
    async fn offline_downloads_wait_without_failing() {
        let dir = tempfile::tempdir().unwrap();
        let core = Arc::new(Core::new(dir.path().to_path_buf()).await.unwrap());
        core.downloads.set_offline(true);
        tokio::spawn(core.clone().run_downloads());

        // no extension is called that, so it fails as soon as it is tried
        core.downloads.queue.add(vec![Download { client: Some("none".to_string()), ..queue::tests::episode(1) }]);
        core.downloads.wake();
        let attempts = || core.downloads.live.lock().unwrap().values().map(|live| live.speed.failed_attempts).sum::<u32>();
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert_eq!((core.downloads.list()[0].active, attempts()), (false, 0));

        core.downloads.set_offline(false);
        wait_until("the first attempt", async || attempts() == 1).await;
        assert_eq!(core.downloads.list()[0].state, DownloadState::Queued);
        core.shut_down().await;
    }

    #[tokio::test]
    async fn torrents_are_only_reused_unattended_and_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::new(dir.path().to_path_buf()).await.unwrap();
        let pick = |episode, size| {
            let torrent = EpisodeTorrent { magnet_link: "pack".to_string(), file_index: 0, size };
            core.selections.save(9, [Selection { season: 1, episode, torrent }]);
        };
        pick(1, Some(100));
        pick(2, Some(101));
        pick(3, None);
        let missing = |max_size, picked_magnet: Option<&str>, unattended| {
            let episodes = (1..=3).map(|episode| RequestedEpisode { season: 1, episode, name: None, max_size });
            let request = DownloadRequest {
                media: json!({ "id": 9, "name": "Show" }),
                media_id: 9,
                media_type: "tv".to_string(),
                episodes: episodes.collect(),
                picked_magnets: picked_magnet.map(str::to_string).into_iter().collect(),
                unattended,
            };
            core.download(request).iter().map(|requested| requested.episode).collect::<Vec<_>>()
        };

        assert_eq!(missing(None, None, false), [1, 2, 3]);
        assert_eq!(missing(None, Some("another"), false), [1, 2, 3]);
        assert!(core.downloads.list().is_empty());
        assert_eq!(missing(Some(100), None, true), [2, 3]);
        assert_eq!(missing(Some(100), Some("pack"), false), [0; 0]);
        // they are downloading by now, so there is nothing to ask
        assert_eq!(missing(Some(1), None, false), [0; 0]);
        core.shut_down().await;
    }

    #[tokio::test]
    async fn a_watched_download_goes_and_brings_the_next_ones() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::new(dir.path().to_path_buf()).await.unwrap();
        core.downloads.queue.add(vec![queue::tests::episode(1)]);
        let watch = |position| {
            let update = json!({
                "mediaId": 9, "mediaType": "tv", "season": 1, "episode": 1, "position": position, "duration": 1000.0,
            });
            core.record_watch_progress(serde_json::from_value(update).unwrap()).unwrap();
            let status = core.downloads.list().remove(0);
            (status.to_delete, status.next_wanted)
        };
        let ids = [queue::tests::episode(1).id];

        // both are off at first, and what was watched by then stays
        assert_eq!(watch(950.0), (false, false));
        core.settings.save(Settings { delete_watched: true, keep_next_episodes: 2, ..Settings::default() });
        assert_eq!(watch(960.0), (false, false));

        assert_eq!(watch(100.0), (false, false));
        assert_eq!(watch(950.0), (true, true));
        core.downloads.keep(&ids);
        core.downloads.forget_next(&ids);
        assert_eq!(watch(990.0), (false, false), "the credits change nothing");
        core.shut_down().await;
    }

    #[tokio::test]
    async fn episodes_without_a_source_are_listed_until_one_is_picked() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::new(dir.path().to_path_buf()).await.unwrap();
        let request = |picked: &str, unattended| DownloadRequest {
            media: json!({ "id": 9, "name": "Show" }),
            media_id: 9,
            media_type: "tv".to_string(),
            episodes: vec![RequestedEpisode { season: 1, episode: 1, name: None, max_size: None }],
            picked_magnets: vec![picked.to_string()],
            unattended,
        };
        let states = || core.downloads.list().iter().map(|status| status.state).collect::<Vec<_>>();
        assert_eq!((core.download(request("", false)).len(), states().len()), (1, 0));
        assert_eq!((core.download(request("", true)).len(), states()), (1, vec![DownloadState::Unsourced]));

        // there is nothing to resume or to play
        core.downloads.resume(&[queue::tests::episode(1).id]);
        assert_eq!(states(), [DownloadState::Unsourced]);
        assert!(core.downloads.unfinished_torrents().is_empty());
        assert!(core.prepare_saved_playback(9, "tv", Some(1), Some(1)).await.unwrap().is_none());

        let torrent = EpisodeTorrent { magnet_link: SINTEL.to_string(), file_index: 0, size: None };
        core.selections.save(9, [Selection { season: 1, episode: 1, torrent }]);
        assert!(core.download(request(SINTEL, false)).is_empty());
        assert_eq!(states(), [DownloadState::Queued]);
        core.shut_down().await;
    }

    async fn first_bytes(url: &str) -> Vec<u8> {
        let request = reqwest::Client::new().get(url).header("range", "bytes=0-999");
        request.send().await.unwrap().bytes().await.unwrap().to_vec()
    }

    /// one file of a torrent is about to play when another one is downloaded.
    async fn download_beside_a_stream(meddle: impl AsyncFn(&Core)) {
        let dir = tempfile::tempdir().unwrap();
        let core = Arc::new(Core::new(dir.path().to_path_buf()).await.unwrap());
        tokio::spawn(core.clone().run_downloads());

        let handle_id = core.torrents.add(SINTEL).await.unwrap();
        let video = core.torrents.video_files(handle_id).unwrap()[0].index;
        core.torrents.warm(SINTEL, video).await.unwrap();
        meddle(&core).await;

        let subtitles = if video == 0 { 1 } else { 0 };
        let mut download = queue::tests::episode(1);
        download.magnet_link = SINTEL.to_string();
        download.file_index = subtitles;
        core.downloads.create_folder(&download);
        core.downloads.queue.add(vec![download]);
        core.downloads.wake();
        wait_until("the download", async || core.downloads.list()[0].state != DownloadState::Queued).await;
        let status = core.downloads.list().remove(0);
        assert_eq!((status.state, status.error), (DownloadState::Done, None));
        core.shut_down().await;
    }

    #[ignore = "uses the network"]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_download_outlives_the_cleanup_before_a_stream() {
        download_beside_a_stream(async |core| core.torrents.wipe_downloads().await.unwrap()).await;
    }

    #[ignore = "uses the network"]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_download_starts_over_when_its_file_was_deleted() {
        download_beside_a_stream(async |core| {
            std::fs::remove_dir_all(core.downloads.dir.with_file_name("torrents")).unwrap();
        })
        .await;
    }

    #[ignore = "downloads part of a film from the internet"]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_resumed_film_has_enough_to_start_with() {
        let dir = tempfile::tempdir().unwrap();
        let core = Arc::new(Core::new(dir.path().to_path_buf()).await.unwrap());
        let files = core.torrent_files(SINTEL, None, None, None).await.unwrap();
        let film = files.files.iter().find(|file| file.name.ends_with(".mp4")).unwrap().index;
        let handle_id = core.torrents.add(SINTEL).await.unwrap();
        core.torrents.prepare_stream(handle_id, film, Some(0.6)).await.unwrap();
        wait_until("the stream", async || {
            core.torrents.stream_status(handle_id, film).await.is_ok_and(|status| status.url.is_some())
        })
        .await;
        let ranges = core.torrents.playable_ranges(handle_id, film).await.unwrap();
        // ten of its 888 seconds
        let has_start = |(start, end): &(f64, f64)| *start <= 0.6 && *end >= 0.6 + 10.0 / 888.0;
        assert!(ranges.iter().any(has_start), "{ranges:?}");
        core.shut_down().await;
    }

    /// a freely licensed film is watched while it downloads, and again once it has.
    #[ignore = "downloads 130 MB from the internet"]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_film_plays_during_and_after_its_download() {
        let dir = tempfile::tempdir().unwrap();
        let core = Arc::new(Core::new(dir.path().to_path_buf()).await.unwrap());
        tokio::spawn(core.clone().run_downloads());

        let files = core.torrent_files(SINTEL, None, None, None).await.unwrap().files;
        let file_index = files.iter().find(|file| file.name.ends_with(".mp4")).unwrap().index;
        let request = || DownloadRequest {
            media: json!({ "id": 45745, "title": "Sintel" }),
            media_id: 45745,
            media_type: "movie".to_string(),
            episodes: vec![RequestedEpisode { season: 0, episode: 0, name: None, max_size: None }],
            picked_magnets: Vec::new(),
            unattended: false,
        };
        assert_eq!(core.download(request()).len(), 1, "nothing is picked yet");
        let torrent = EpisodeTorrent { magnet_link: SINTEL.to_string(), file_index, size: None };
        core.selections.save(45745, [Selection { season: 0, episode: 0, torrent }]);
        assert!(core.download(request()).is_empty());

        let status = || core.downloads.list().remove(0);
        wait_until("the first bytes", async || status().downloaded > 0).await;
        core.torrents.wipe_downloads().await.unwrap();
        assert!(status().downloaded > 0);

        let plan = core.prepare_saved_playback(45745, "movie", None, None).await.unwrap().unwrap();
        assert_eq!(plan.saved_file_url, None);
        let handle_id = plan.handle_id.unwrap();
        core.torrents.prepare_stream(handle_id, file_index, None).await.unwrap();
        let stream_url = async || core.torrents.stream_status(handle_id, file_index).await.unwrap().url;
        wait_until("the stream", async || stream_url().await.is_some()).await;
        let streamed = first_bytes(&stream_url().await.unwrap()).await;
        core.torrents.stop_playing().await;

        wait_until("the download", async || status().state == DownloadState::Done).await;
        let plan = core.prepare_saved_playback(45745, "movie", None, None).await.unwrap().unwrap();
        assert_eq!((plan.handle_id, first_bytes(&plan.saved_file_url.unwrap()).await), (None, streamed));
        let torrents = dir.path().join("torrents");
        wait_until("the cleanup", async || std::fs::read_dir(&torrents).unwrap().count() == 0).await;

        core.downloads.remove(&["45745-movie".to_string()]).await;
        assert_eq!(std::fs::read_dir(dir.path().join("downloads")).unwrap().count(), 0);
        core.shut_down().await;
    }
}
