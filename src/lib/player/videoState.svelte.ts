import type { MpvChapter, MpvEvents, MpvTrack, TimeRange } from "../types/mpv";
import { seekTo, setMpvOption, setPaused } from "./mpv";

export interface Chapter extends TimeRange {
  title: string;
  /** an opening, a recap or credits */
  skippable: boolean;
  /** the credits, after which the next episode can start */
  ending: boolean;
}

// a held arrow key repeats faster than mpv can seek
const SEEK_INTERVAL_MS = 80;

/** what mpv is doing right now, mirrored from its events */
export class VideoState {
  time = $state(0);
  duration = $state(0);
  playing = $state(false);
  /** waiting for data, which stops the picture */
  stalled = $state(false);
  speed = $state(1);
  /** width divided by height */
  aspect = $state(16 / 9);
  tracks = $state.raw<MpvTrack[]>([]);
  /** what mpv holds in memory */
  cached = $state.raw<TimeRange[]>([]);
  #chapters = $state.raw<MpvChapter[]>([]);
  #pendingSeek: number | null = null;
  #seekTimer: ReturnType<typeof setTimeout> | undefined;

  readonly chapters = $derived<Chapter[]>(
    this.#chapters.map(({ time, title, is_skippable, is_ending }, index) => ({
      start: time,
      end: this.#chapters[index + 1]?.time ?? this.duration,
      title: title || `Chapter ${index + 1}`,
      skippable: is_skippable,
      ending: is_ending,
    })),
  );
  readonly chapter = $derived(this.chapters.findLast(({ start }) => start <= this.time) ?? null);
  /** seconds that can play without loading anything */
  readonly bufferedAhead = $derived.by(() => {
    const range = this.cached.find(({ start, end }) => start <= this.time && end >= this.time);
    return range ? range.end - this.time : 0;
  });

  readProgress(progress: MpvEvents["mpv-progress-update"]) {
    if (this.#pendingSeek === null) this.time = progress.time_pos;
    if (progress.duration) this.duration = progress.duration;
    this.playing = progress.is_playing;
    this.stalled = progress.is_buffering || progress.is_seeking;
  }

  readChapters(chapters: MpvChapter[]) {
    this.#chapters = chapters.toSorted((a, b) => a.time - b.time);
  }

  /** false when the shape stayed the same */
  readSize([width, height]: [number, number]): boolean {
    if (!(width > 0 && height > 0) || Math.abs(width / height - this.aspect) < 0.005) return false;
    this.aspect = width / height;
    return true;
  }

  togglePause() {
    this.setPlaying(!this.playing);
  }

  setPlaying(playing: boolean) {
    // mpv confirms later, and another key press can come before that
    this.playing = playing;
    setPaused(!playing);
  }

  /** seeks right away, then at most every few frames while more seeks follow */
  seek(seconds: number) {
    this.time = Math.max(0, this.duration ? Math.min(seconds, this.duration) : seconds);
    this.#pendingSeek = this.time;
    if (this.#seekTimer === undefined) this.#flushSeek();
  }

  setSpeed(speed: number) {
    this.speed = speed;
    setMpvOption("speed", speed);
  }

  #flushSeek() {
    this.#seekTimer = undefined;
    if (this.#pendingSeek === null) return;
    seekTo(this.#pendingSeek);
    this.#pendingSeek = null;
    this.#seekTimer = setTimeout(() => this.#flushSeek(), SEEK_INTERVAL_MS);
  }
}
