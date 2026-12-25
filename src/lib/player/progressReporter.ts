import { watchProgressStore } from "../stores/watchProgressStore";
import type { PlayerRequest } from "../types/player";
import type { EpisodeGuide } from "./episodeGuide.svelte";
import type { VideoState } from "./videoState.svelte";

const INTERVAL_MS = 10_000;

/** tells the backend how far playback got. what counts as watched is decided there */
export class ProgressReporter {
  #request: PlayerRequest;
  #video: VideoState;
  #guide: EpisodeGuide;
  #completed = false;
  #inHistory = false;
  #timer: ReturnType<typeof setInterval> | undefined;

  constructor(request: PlayerRequest, video: VideoState, guide: EpisodeGuide) {
    this.#request = request;
    this.#video = video;
    this.#guide = guide;
  }

  start() {
    this.#timer = setInterval(() => {
      if (!this.#video.playing || this.#video.time <= 0) return;
      // the details are only needed once, to list the title in the watch history
      this.report({ withDetails: !this.#inHistory });
      this.#inHistory = true;
    }, INTERVAL_MS);
  }

  stop() {
    clearInterval(this.#timer);
    this.report();
  }

  complete() {
    if (this.#completed) return;
    this.#completed = true;
    this.report();
  }

  report({ withDetails = false } = {}) {
    // without a duration the file never opened, and there is nothing to say about it
    if (!this.#video.duration) return;
    const { mediaId, mediaType, seasonNum: season, episodeNum: episode } = this.#request;
    watchProgressStore.recordProgress({
      mediaId,
      mediaType,
      season,
      episode,
      position: this.#video.time,
      duration: this.#video.duration,
      completed: this.#completed,
      media: withDetails ? this.#details() : null,
    });
  }

  #details() {
    const { metadata } = this.#request;
    const { show } = this.#guide;
    return show ? { ...metadata, seasons: show.seasons, number_of_seasons: show.number_of_seasons } : metadata;
  }
}
