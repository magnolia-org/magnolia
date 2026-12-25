import { wipeTorrentFiles } from "../api/backend";
import type { PlaybackLoading, PlaybackTarget, PlayerRequest } from "../types/player";
import type { MediaType } from "../types/tmdb";

/**
 * what is playing or about to. the player mounts while its stream still loads, and the
 * loading screen covers it until the first frame is ready
 */
class PlaybackSession {
  player = $state.raw<PlayerRequest | null>(null);
  loading = $state.raw<PlaybackLoading | null>(null);
  /** the title bar and the traffic lights leave while the player hides its controls */
  hidesWindowFrame = $state(false);
  #attempt = 0;

  get isWatching(): boolean {
    return this.player !== null && this.loading === null;
  }

  /** whether this title is the one playing or loading */
  concerns(mediaId: number, mediaType: MediaType): boolean {
    const current = this.loading ?? (this.player && targetOf(this.player));
    return current?.media.id === mediaId && current.mediaType === mediaType;
  }

  /** shows the loading screen. the returned attempt goes stale once another one starts or the user stops */
  begin(target: PlaybackTarget, retry: () => void): number {
    // unmounting first lets the old player stop mpv before a new one uses it
    this.player = null;
    this.loading = { ...target, stage: "peers", peers: 0, speed: 0, service: null, error: null, retry };
    return ++this.#attempt;
  }

  isCurrent(attempt: number): boolean {
    return attempt === this.#attempt;
  }

  async open(request: PlayerRequest, attempt = this.begin(targetOf(request), () => this.open(request))) {
    await wipeTorrentFiles().catch((error) => console.error("failed to wipe old torrent files:", error));
    if (this.isCurrent(attempt)) this.player = request;
  }

  update(changes: Partial<Pick<PlaybackLoading, "stage" | "peers" | "speed" | "service">>) {
    if (this.loading) this.loading = { ...this.loading, ...changes };
  }

  /** how the stream does while the player gathers enough of it to start */
  reportBuffering(peers: number, speed: number) {
    if (this.loading && this.loading.stage !== "error") this.update({ stage: "buffering", peers, speed });
  }

  /** also covers a stream that dies while the video is already playing */
  fail(error: string) {
    const request = this.player;
    const loading = this.loading ?? (request && {
      ...targetOf(request),
      peers: 0,
      speed: 0,
      service: null,
      retry: () => this.open(request),
    });
    if (loading) this.loading = { ...loading, stage: "error", error };
  }

  finishLoading() {
    this.loading = null;
  }

  close() {
    this.#attempt++;
    this.player = null;
    this.loading = null;
  }
}

function targetOf(request: PlayerRequest): PlaybackTarget {
  return {
    media: { ...request.metadata, id: Number(request.mediaId) },
    mediaType: request.mediaType,
    season: request.seasonNum,
    episode: request.episodeNum,
  };
}

export const playback = new PlaybackSession();
