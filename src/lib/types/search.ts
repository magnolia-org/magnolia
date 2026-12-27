import type { EpisodeTarget } from "../title/playTarget";
import type { MediaType } from "./tmdb";

/** what a release name says about its content */
export interface ReleaseInfo {
  season: number | null;
  season_end: number | null;
  episode: number | null;
  episode_end: number | null;
  /** "seasons" and "episodes" are ranges, "unknown" is mostly movies */
  scope: "unknown" | "episode" | "episodes" | "season" | "seasons" | "complete";
  resolution: Resolution | null;
  upscaled: boolean;
  source: string | null;
  /** cam, telesync and screener rips */
  low_quality: boolean;
  service: string | null;
  video_codec: string | null;
  bit_depth: number | null;
  /** best first */
  hdr: string[];
  audio_codec: string | null;
  audio_channels: string | null;
  atmos: boolean;
  languages: string[];
  dual_audio: boolean;
  multi_audio: boolean;
  dubbed: boolean;
  /** "foreign" is any language but english, "hardcoded" is burned into the picture */
  subtitles: "english" | "multi" | "foreign" | "hardcoded" | "none" | null;
  group: string | null;
  editions: string[];
}

export type Resolution = "8K" | "4K" | "1440p" | "1080p" | "720p" | "SD";

export interface TorrentResult extends ReleaseInfo {
  title: string;
  size: string;
  size_bytes: number;
  seeds: number;
  peers: number;
  magnet_link: string;
  info_hash: string | null;
  provider: string;
  /** every tracker that listed this torrent */
  providers: string[];
  /** unix seconds */
  uploaded: number | null;
  /** how it relates to the wanted movie or episode. a pack is a batch that holds the episode */
  match_kind: "exact" | "pack" | "unknown" | "mismatch";
  relevance: number;
  /** which of the episodes to download this holds, when it is a single episode */
  wanted_episode: EpisodeTarget | null;
}

export interface TorrentSearchRequest {
  tmdbId: number;
  mediaType: MediaType;
  title: string;
  /** what the user typed instead of the title */
  query: string | null;
  genreIds: number[];
  releaseYear: number | null;
  season: number;
  episode: number;
  imdbId: string | null;
  /** null uses the saved preference, an empty list means auto */
  trackers: string[] | null;
  originalLanguage: string | null;
  seasonEpisodeCounts: Record<number, number>;
  episodeAirDate: string | null;
  /** every episode that is to be downloaded, empty when one is to be played */
  wanted: EpisodeTarget[];
}

export interface TorrentSearchResponse {
  query: string;
  media_type: string;
  results: TorrentResult[];
}

/** where an episode falls in anilist's numbering */
export interface AnimeEpisode {
  title: string;
  season: number;
  episode: number;
}

interface TrackerJob {
  tracker_id: string;
  tracker: string;
  kind: string;
  query: string;
}

export interface SearchJob extends TrackerJob {
  status: "running" | "done" | "failed";
  count: number;
  error: string | null;
  cached?: boolean;
  elapsed_ms?: number;
}

export type SearchEvent = { search_id: number } & (
  | { type: "started"; query: string; media_type: string; anime: AnimeEpisode | null; jobs: TrackerJob[] }
  | { type: "jobs_added"; reason: string; jobs: TrackerJob[] }
  | { type: "results"; results: TorrentResult[] }
  | { type: "job_finished"; job: TrackerJob; count: number; error: string | null; cached: boolean; elapsed_ms: number }
  | { type: "finished" }
);

export interface SearchSnapshot {
  query: string;
  mediaType: string;
  note: string;
  anime: AnimeEpisode | null;
  jobs: SearchJob[];
  results: TorrentResult[];
  done: boolean;
}
