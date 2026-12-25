import type { MediaDetails, MediaItem, MediaType, SeasonDetails } from "./tmdb";

/** a queued download is either downloading or waiting for its turn */
export type DownloadState = "queued" | "paused" | "failed" | "done";

/** a movie or episode that is, or will be, on this computer. movies are season 0, episode 0 */
export interface Download {
  id: string;
  media_id: number;
  media_type: MediaType;
  season: number;
  episode: number;
  media: MediaItem;
  episode_name: string | null;
  state: DownloadState;
  error: string | null;
  /** bytes, 0 until it is known */
  size: number;
  downloaded: number;
  /** false while others go first */
  active: boolean;
  /** bytes per second */
  speed: number;
  /** null when it doesn't come from a torrent */
  peers: number | null;
}

export interface EpisodeToDownload {
  season: number;
  episode: number;
  name: string | null;
}

export interface DownloadRequest {
  media: MediaItem;
  mediaId: number;
  mediaType: MediaType;
  episodes: EpisodeToDownload[];
  /** kept to show the title offline */
  details: MediaDetails;
  seasons: Record<number, SeasonDetails>;
  artwork: { size: string; path: string }[];
}

export interface SavedTitle {
  details: MediaDetails;
  seasons: Record<string, SeasonDetails>;
}
