import { invoke } from "@tauri-apps/api/core";
import type {
  AvailableUpdate,
  EpisodeSlot,
  EpisodeTorrent,
  Extension,
  MediaFile,
  OnlineSubtitle,
  PlaybackPlan,
  ResumeTarget,
  Settings,
  StreamingClient,
  StreamStats,
  StreamStatus,
  SubtitleImport,
  TorrentFiles,
  TorrentSelections,
  SubtitlePick,
  TrackPreference,
  VideoRenderer,
  WatchProgressEntry,
} from "../types/backend";
import type { Download, DownloadRequest, EpisodeToDownload, SavedTitle } from "../types/downloads";
import type { ReleaseInfo, TorrentResult } from "../types/search";
import type { PlaybackSource, PlaybackTarget } from "../types/player";
import type { MediaDetails, MediaType, SeasonSummary } from "../types/tmdb";

// titles

export function checkIsAnime(details: MediaDetails, mediaType: MediaType) {
  return invoke<boolean>("check_is_anime", {
    tmdbId: details.id,
    mediaType,
    genreIds: (details.genres ?? []).map((genre) => genre.id),
    originalLanguage: details.original_language ?? null,
  });
}

/** finds the anime episodes that share a file, each group in order. null for anything else */
export function findEpisodeGroups(
  tmdbId: number,
  episodes: { season: number; episode: number; airDate: string | null }[],
) {
  return invoke<EpisodeSlot[][] | null>("find_episode_groups", { tmdbId, episodes });
}

/** where to continue from, or null when there is nothing to resume. `progress` replaces the saved position */
export function getResumeTarget(
  mediaId: number,
  mediaType: MediaType,
  seasons: SeasonSummary[],
  progress: WatchProgressEntry | null = null,
) {
  return invoke<ResumeTarget | null>("get_resume_target", {
    mediaId,
    mediaType,
    seasons: seasons.map(({ season_number, episode_count }) => ({ season_number, episode_count: episode_count ?? 0 })),
    progress,
  });
}

export function openExternalUrl(url: string) {
  return invoke<void>("open_external_url", { url });
}

// torrents picked for a title. movies are saved as season 0, episode 0

export function getSavedSelection(showId: number, season: number, episode: number) {
  return invoke<EpisodeTorrent | null>("get_saved_selection", { showId, season, episode });
}

export function saveSelection(showId: number, season: number, episode: number, magnetLink: string, file: MediaFile) {
  const { index: fileIndex, size } = file;
  return invoke<void>("save_torrent_selection", { showId, season, episode, magnetLink, fileIndex, size });
}

export function getTorrentFiles(
  magnetLink: string,
  target: { season: number; episode: number } | null,
  mediaType: MediaType,
) {
  return invoke<TorrentFiles>("get_torrent_files", {
    magnetLink,
    season: target?.season ?? null,
    episode: target?.episode ?? null,
    mediaType,
  });
}

/** finds the episode's file and remembers it, along with every other episode in the torrent */
export function autoAssignFiles(
  showId: number,
  mediaType: MediaType,
  target: { season: number; episode: number },
  magnetLink: string,
  files: MediaFile[],
) {
  return invoke<MediaFile | null>("auto_assign_torrent_files", { showId, mediaType, ...target, magnetLink, files });
}

/** remembers the torrent of each episode. returns how many of them have it */
export function assignEpisodeTorrents(showId: number, mediaType: MediaType, releases: TorrentResult[]) {
  const picks = releases.flatMap(({ wanted_episode, magnet_link }) =>
    wanted_episode ? { ...wanted_episode, magnetLink: magnet_link } : [],
  );
  return invoke<number>("assign_episode_torrents", { showId, mediaType, picks });
}

export function getAllSelections(showId: number) {
  return invoke<TorrentSelections | null>("get_all_torrent_selections", { showId });
}

/** every episode that plays from this torrent goes back to having none */
export function removeTorrent(showId: number, magnetLink: string) {
  return invoke<void>("remove_torrent_all_assignments", { showId, magnetLink });
}

/** rejects with the reason when the link is not a magnet link */
export function parseMagnetLink(link: string) {
  return invoke<TorrentResult>("parse_magnet_link", { link });
}

export function openTorrentFile(path: string) {
  return invoke<TorrentResult>("open_torrent_file", { path });
}

export function parseReleaseTitle(title: string) {
  return invoke<ReleaseInfo>("parse_release_title", { title });
}

// subtitle packs

/** the episodes with an imported subtitle, by season */
export function getSubtitlePackCoverage(showId: number) {
  return invoke<Record<string, number[]>>("get_subtitle_pack_coverage", { showId });
}

export function importSubtitlePack(showId: number, paths: string[]) {
  return invoke<SubtitleImport>("import_subtitle_pack", { showId, paths });
}

export function removePackSubtitle(showId: number, season: number, episode: number) {
  return invoke<void>("remove_subtitle_pack_episode", { showId, season, episode });
}

export function clearSubtitlePack(showId: number) {
  return invoke<void>("clear_subtitle_pack", { showId });
}

// downloads

export function getDownloads() {
  return invoke<Download[]>("get_downloads");
}

/** returns the episodes that need a torrent picked before they can be downloaded */
export function startDownloads(request: DownloadRequest) {
  return invoke<EpisodeToDownload[]>("start_downloads", { request });
}

export function pauseDownloads(ids: string[]) {
  return invoke<void>("pause_downloads", { ids });
}

export function resumeDownloads(ids: string[]) {
  return invoke<void>("resume_downloads", { ids });
}

export function removeDownloads(ids: string[]) {
  return invoke<void>("remove_downloads", { ids });
}

/** watched ones that were to be deleted stay */
export function keepDownloads(ids: string[]) {
  return invoke<void>("keep_downloads", { ids });
}

/** the episodes after these have been asked for */
export function forgetNextEpisodes(ids: string[]) {
  return invoke<void>("forget_next_episodes", { ids });
}

/** holds every download while offline */
export function setOffline(offline: boolean) {
  return invoke<void>("set_offline", { offline });
}

/** titles whose downloads can't be shown offline yet */
export function getUnsavedTitles() {
  return invoke<{ media_id: number; media_type: MediaType }[]>("get_unsaved_titles");
}

/** keeps a title until its last download is deleted */
export function saveTitle(mediaId: number, mediaType: MediaType, title: SavedTitle) {
  return invoke<void>("save_title", { mediaId, mediaType, title });
}

/** starts getting the images of saved titles that aren't there yet */
export function completeSavedImages() {
  return invoke<void>("complete_saved_images");
}

/** what `saveTitle` kept of a downloaded title, null for any other */
export function getSavedTitle(mediaId: number, mediaType: MediaType) {
  return invoke<SavedTitle | null>("get_saved_title", { mediaId, mediaType });
}

// extensions

export function listExtensions() {
  return invoke<Extension[]>("list_extensions");
}

export function installExtensionFromUrl(url: string) {
  return invoke<void>("install_extension_from_url", { url });
}

export function installExtensionFromPath(path: string) {
  return invoke<void>("install_extension_from_path", { path });
}

export function removeExtension(id: string) {
  return invoke<void>("remove_extension", { id });
}

export function setExtensionEnabled(id: string, enabled: boolean) {
  return invoke<void>("set_extension_enabled", { id, enabled });
}

export function setExtensionFields(id: string, values: Record<string, string>) {
  return invoke<void>("set_extension_field_values", { id, values });
}

// app

export function getSettings() {
  return invoke<Settings>("get_settings");
}

export function saveSettings(settings: Settings) {
  return invoke<void>("save_settings", { settings });
}

/** null when this is the newest version */
export function checkForUpdate() {
  return invoke<AvailableUpdate | null>("check_for_update");
}

/** downloads what the last check found */
export function downloadUpdate() {
  return invoke<void>("download_update");
}

/** closes the app when it works */
export function installUpdate() {
  return invoke<void>("install_update");
}

// playback

/** lets the saved torrent connect early, so pressing play finds it ready */
export function warmUpPlayback(mediaId: number, mediaType: MediaType, season: number | null, episode: number | null) {
  return invoke<void>("warm_up_playback", { mediaId, mediaType, season, episode });
}

export function preparePlayback({ media, mediaType, season, episode }: PlaybackTarget, source: PlaybackSource) {
  return invoke<PlaybackPlan>("prepare_playback", {
    request: { mediaId: media.id, mediaType, season, episode, ...source },
  });
}

/** null when the title page has to decide what to play */
export function planQuickPlay(mediaId: number, mediaType: MediaType) {
  return invoke<PlaybackPlan | null>("plan_quick_play", { mediaId, mediaType });
}

export function wipeTorrentFiles() {
  return invoke<void>("wipe_all_torrent_files");
}

/** the debrid extension that streams torrents, or null for the built-in client */
export function getStreamingClient() {
  return invoke<StreamingClient | null>("get_streaming_client");
}

export function resolveDebridStream(client: StreamingClient, request: {
  magnetLink: string;
  fileIndex: number | null;
  season: number | null;
  episode: number | null;
  mediaType: MediaType;
}) {
  return invoke<string>("resolve_debrid_stream", {
    id: client.id,
    file: {
      magnet: request.magnetLink,
      file_id: request.fileIndex,
      file_name: null,
      season: request.season,
      episode: request.episode,
      media_type: request.mediaType,
    },
  });
}

export function prepareStream(handleId: number, fileIndex: number, resumeFraction: number | null) {
  return invoke<void>("prepare_stream", { handleId, fileIndex, resumeFraction });
}

export function getStreamStatus(handleId: number, fileIndex: number) {
  return invoke<StreamStatus>("get_stream_status", { handleId, fileIndex });
}

/** null when it has neither a download nor a saved torrent */
export function prepareSavedPlayback(
  mediaId: number,
  mediaType: MediaType,
  season: number | null,
  episode: number | null,
) {
  return invoke<PlaybackPlan | null>("prepare_saved_playback", { mediaId, mediaType, season, episode });
}

// while the video plays

export function getStreamStats(handleId: number, fileIndex: number) {
  return invoke<StreamStats>("get_stream_stats", { handleId, fileIndex });
}

/** why the torrent stopped for good, or null while it is fine */
export function getStreamError(handleId: number) {
  return invoke<string | null>("get_stream_error", { handleId });
}

/** the parts of the video that are downloaded, by time, each as [start, end] from 0 to 1 */
export function getPlayableRanges(handleId: number, fileIndex: number) {
  return invoke<[number, number][]>("get_playable_ranges", { handleId, fileIndex });
}

export function getVideoRenderer() {
  return invoke<VideoRenderer | null>("get_video_renderer");
}

/** the groups `findEpisodeGroups` found the last time */
export function getEpisodeGroups(mediaId: number) {
  return invoke<EpisodeSlot[][]>("get_episode_groups", { mediaId });
}

/** `aspect` keeps the small window in the video's shape while it is resized */
export function setMiniPlayerWindow(active: boolean, aspect: number | null) {
  return invoke<void>("set_mini_player_window", { active, aspect });
}

/** windows only. in physical pixels, null while the button is hidden */
export function placeMaximizeButton(area: { x: number; y: number; width: number; height: number } | null) {
  return invoke<void>("place_maximize_button", { area });
}

export function checkExternalPlayer(player: string, customPath: string) {
  return invoke<boolean>("check_external_player", { player, customPath });
}

export function openInExternalPlayer(player: string, streamUrl: string, title: string, customPath: string) {
  return invoke<void>("open_in_external_player", { player, streamUrl, title, customPath });
}

// subtitles and tracks

interface SubtitleRequest {
  mediaId: number;
  mediaType: MediaType;
  season: number | null;
  episode: number | null;
  imdbId: string | null;
  tvdbId: number | null;
  episodeImdbId: string | null;
  /** codes such as "en" or "pt-BR", the preferred one first */
  languages: string[];
  /** what the video plays from, which tells what subtitles fit it */
  torrent: { magnetLink: string; fileIndex: number } | null;
}

/** the best first. `automatic` leaves out extensions that may only be asked by hand */
export function findSubtitles(request: SubtitleRequest, { automatic }: { automatic: boolean }) {
  const { mediaId, mediaType, season, episode, imdbId, tvdbId, episodeImdbId, languages, torrent } = request;
  return invoke<OnlineSubtitle[]>("find_subtitles", {
    request: {
      tmdb_id: String(mediaId),
      imdb_id: imdbId,
      tvdb_id: tvdbId,
      media_type: mediaType,
      season,
      episode,
      episode_imdb_id: episodeImdbId,
      languages,
    },
    torrent: torrent && { magnet_link: torrent.magnetLink, file_index: torrent.fileIndex },
    automatic,
  });
}

/** returns where the subtitles were saved */
export function downloadSubtitle({ url, encoding }: OnlineSubtitle) {
  return invoke<string>("download_subtitle", { url, encoding });
}

/** the file from an imported subtitle pack, if one covers the episode */
export function getPackSubtitle(showId: number, season: number, episode: number) {
  return invoke<string | null>("get_subtitle_pack_for_episode", { showId, season, episode });
}

export function getTrackPreference(magnetLink: string) {
  return invoke<TrackPreference | null>("get_track_preference", { magnetLink });
}

export function saveTrackPreference(magnetLink: string, preference: TrackPreference) {
  return invoke<void>("save_track_preference", { magnetLink, preference });
}

export function getSubtitlePick(showId: number) {
  return invoke<SubtitlePick | null>("get_subtitle_pick", { showId });
}

/** null forgets the last one */
export function saveSubtitlePick(showId: number, pick: SubtitlePick | null) {
  return invoke<void>("save_subtitle_pick", { showId, pick });
}
