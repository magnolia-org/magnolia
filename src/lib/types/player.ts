import type { MediaItem, MediaType } from "./tmdb";

/** a file picked from a torrent */
export interface PlaybackSource {
  magnetLink: string;
  fileIndex: number;
  /** set when the torrent is already open in the backend */
  handleId: number | null;
}

/** what to play; season and episode are null for movies */
export interface PlaybackTarget {
  media: MediaItem;
  mediaType: MediaType;
  season: number | null;
  episode: number | null;
}

/** the props of the video player */
export interface PlayerRequest {
  title: string;
  metadata: MediaItem;
  handleId: number | null;
  fileIndex: number | null;
  magnetLink: string | null;
  /** set for a finished download, which needs no torrent */
  savedFileUrl: string | null;
  initialTimestamp: number;
  mediaId: number;
  mediaType: MediaType;
  seasonNum: number | null;
  episodeNum: number | null;
}

export type LoadingStage = "peers" | "buffering" | "starting" | "error";

export interface PlaybackLoading extends PlaybackTarget {
  stage: LoadingStage;
  peers: number;
  /** bytes per second */
  speed: number;
  /** the debrid service streaming this, if any */
  service: string | null;
  error: string | null;
  retry: () => void;
}
