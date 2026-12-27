import type { ChosenLogo, MediaDetails, MediaItem, MediaType, SeasonDetails } from "./tmdb";

/** a queued download is either downloading or waiting for its turn, an unsourced one needs a torrent picked first */
export type DownloadState = "queued" | "paused" | "failed" | "done" | "unsourced";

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
  /** it was watched, so it goes unless the user wants to keep it */
  to_delete: boolean;
  /** it was watched, and the episodes after it are still to be downloaded */
  next_wanted: boolean;
}

export interface EpisodeToDownload {
  season: number;
  episode: number;
  name: string | null;
  /** the most bytes its file may have, null for any size */
  max_size: number | null;
}

export interface DownloadRequest {
  media: MediaItem;
  mediaId: number;
  mediaType: MediaType;
  episodes: EpisodeToDownload[];
  /** torrents just picked for this. the ones episodes play from are not used otherwise */
  pickedMagnets: string[];
  /**
   * nobody is there to pick, so torrents that are small enough are used again, and episodes without one are listed
   * for later
   */
  unattended: boolean;
}

/** what is kept to show a downloaded title offline */
export interface SavedTitle {
  details: MediaDetails;
  seasons: Record<string, SeasonDetails>;
  logo: ChosenLogo | null;
}
