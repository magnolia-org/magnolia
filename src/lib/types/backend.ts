import type { MediaItem, MediaType } from "./tmdb";

export interface WatchProgressEntry {
  currentTimestamp?: number;
  duration?: number;
  currentSeason?: number;
  currentEpisode?: number;
  watched?: boolean;
}

/** keyed `<id>-<type>` for titles and `<id>-tv-S<season>-E<episode>` for episodes */
export type WatchProgressMap = Record<string, WatchProgressEntry | undefined>;

export interface WatchProgressUpdate {
  mediaId: number;
  mediaType: MediaType;
  season?: number | null;
  episode?: number | null;
  position: number;
  duration: number;
  completed?: boolean;
  media?: unknown;
}

export interface ResumeTarget {
  season: number | null;
  episode: number | null;
  timestamp: number;
}

export interface MediaFile {
  index: number;
  name: string;
  size: number;
  path: string;
}

export interface TorrentFiles {
  /** null when a debrid client holds the torrent */
  handle_id: number | null;
  files: MediaFile[];
}

export interface EpisodeTorrent {
  magnet_link: string;
  file_index: number;
}

export interface TorrentSelections {
  seasons: Record<string, { episodes: Record<string, EpisodeTorrent> }>;
}

export interface SubtitleImport {
  imported: number;
  /** files whose name says no episode */
  skipped: number;
  errors: string[];
}

export interface Settings {
  external_player: "mpv" | "vlc" | "custom";
  external_player_custom_path: string;
  remember_preferences: boolean;
  show_skip_prompts: boolean;
  autoplay_next_episode: boolean;
  hide_recommendations: boolean;
  /** only show and play what is downloaded, and pause downloads */
  offline_mode: boolean;
  /** how large downloads may be, by the hour */
  download_size: "any" | "medium" | "small";
  /** delete a download once it was watched */
  delete_watched: boolean;
  /** how many episodes to download after one that was watched, 0 for none */
  keep_next_episodes: number;
  check_for_updates: boolean;
  hide_chapter_markers: boolean;
  /** empty for none */
  subtitle_language: string;
  /** move subtitles from outside the video to where people speak */
  sync_subtitles: boolean;
  force_stereo_audio: boolean;
  video_scaling: string;
  /** "builtin" or the id of a debrid extension */
  streaming_client: string;
}

export interface ExtensionField {
  key: string;
  type: "text" | "number" | "checkbox" | "select";
  label?: string | null;
  /** holds a secret, such as an api key */
  hidden: boolean;
  placeholder?: string | null;
  options?: string[] | null;
  default?: string | number | boolean | null;
}

export type ExtensionType = "tracker" | "subtitles" | "debrid";

export interface Extension {
  id: string;
  enabled: boolean;
  /** "preinstalled", "url:<address>" or "file:<path>" */
  origin: string;
  field_values: Record<string, string>;
  manifest: {
    name: string;
    type: ExtensionType;
    version?: string | null;
    /** a base64 encoded png */
    icon?: string | null;
    tracker_name?: string | null;
    debrid_name?: string | null;
    is_anime?: boolean | null;
    can_auto_fetch?: boolean | null;
    fields: ExtensionField[];
  };
}

export interface PlaybackPlan {
  handle_id: number | null;
  file_index: number;
  magnet_link: string;
  season: number | null;
  episode: number | null;
  initial_timestamp: number;
  /** where a finished download plays from */
  saved_file_url: string | null;
}

export interface StreamStatus {
  /** null until enough is downloaded to start */
  url: string | null;
  peers: number;
  /** bytes per second */
  download_speed: number;
}

export interface StreamingClient {
  id: string;
  name: string;
}

/** [season, episode] */
export type EpisodeSlot = [number, number];

export interface HistoryItem extends MediaItem {
  finished: boolean;
  watchedAt?: number;
  watched_at?: number;
  currentSeason?: number;
  currentEpisode?: number;
  currentTimestamp?: number;
  current_season?: number;
  current_episode?: number;
  current_timestamp?: number;
  number_of_seasons: number | null;
  last_season_number: number | null;
  last_season_episode_count: number | null;
}

/** the torrent behind the video. speeds are bytes per second */
export interface StreamStats {
  download_speed: number;
  upload_speed: number;
  downloaded_bytes: number;
  uploaded_bytes: number;
  /** verified bytes of the played file */
  file_bytes: number;
  file_size: number;
  peers: number;
  peers_connecting: number;
  peers_seen: number;
  piece_size: number;
}

/** what draws the video, only known on linux */
export interface VideoRenderer {
  renderer: string;
  gpu: string | null;
  hwdec: string | null;
}

export interface OnlineSubtitle {
  url: string;
  /** a language code or name, depending on the source */
  language: string;
  lang: string;
  source: string;
  is_hearing_impaired: boolean;
  /** only translates the foreign parts */
  is_forced: boolean;
  release_name: string | null;
  /** 0 when the source doesn't say */
  downloads: number;
  /** from 1 to 10, none without votes */
  rating: number | null;
  /** how many people rated it, when the source says */
  votes: number | null;
  /** the text encoding, when the source knows it */
  encoding: string | null;
  /** higher fits the video better */
  score: number;
  /** made for the same kind of release as the video, or the closest there is */
  is_suggested: boolean;
}

/** which of the subtitles found online was picked for a show, to pick its like in other episodes */
export interface SubtitlePick {
  language: string;
  /** the name of the site */
  source: string;
  kind: string | null;
  /** how many like it were listed above it */
  position: number;
}

/** the audio and subtitles picked for a torrent. ids are mpv's track ids */
export interface TrackPreference {
  audio_track_id: number | null;
  audio_language: string | null;
  subtitle_track_id: number | null;
  subtitle_language: string | null;
  /** seconds */
  subtitle_offset: number | null;
  /** whether the offset comes on top of an automatic sync */
  subtitle_synced: boolean;
}

export interface AvailableUpdate {
  version: string;
  /** where its changes are described */
  page_url: string;
  /** false where the package manager installs updates */
  can_install: boolean;
}
