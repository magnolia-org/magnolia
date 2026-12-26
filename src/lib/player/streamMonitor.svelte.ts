import { getStreamError, getStreamStats, getPlayableRanges } from "../api/backend";
import type { StreamStats } from "../types/backend";
import type { Span } from "./seekBar";

/** bytes per second */
export interface SpeedSample {
  down: number;
  up: number;
}

const STATS_INTERVAL_MS = 1000;
const PIECES_INTERVAL_MS = 2000;
/** seconds of history in the speed graph */
export const SPEED_HISTORY = 120;

/** follows the torrent behind the video: its speed, what is on disk, and whether it died */
export class StreamMonitor {
  stats = $state.raw<StreamStats | null>(null);
  samples = $state.raw<SpeedSample[]>([]);
  /** parts of the video that are already downloaded, by time */
  downloaded = $state.raw<Span[]>([]);
  /** false for a debrid stream, which has nothing to follow */
  active = $state(false);

  #handleId = 0;
  #fileIndex = 0;
  #timers: ReturnType<typeof setInterval>[] = [];
  #onerror: (error: string) => void;

  constructor(onerror: (error: string) => void) {
    this.#onerror = onerror;
  }

  start(handleId: number, fileIndex: number) {
    this.stop();
    this.#handleId = handleId;
    this.#fileIndex = fileIndex;
    this.active = true;
    this.#timers = [
      setInterval(() => this.#sampleStats(), STATS_INTERVAL_MS),
      setInterval(() => {
        this.checkError();
        this.#readPieces();
      }, PIECES_INTERVAL_MS),
    ];
  }

  stop() {
    this.#timers.forEach(clearInterval);
    this.#timers = [];
  }

  /**
   * a fatal error, such as a full disk, stops the torrent for good. mpv only notices that the
   * file ended, so this has to be asked for. true when the stream is dead
   */
  async checkError(): Promise<boolean> {
    if (!this.active) return false;
    const error = await getStreamError(this.#handleId).catch(() => null);
    if (!error) return false;
    // checks can overlap, but only the first one reports
    if (this.#timers.length > 0) {
      this.stop();
      this.#onerror(error);
    }
    return true;
  }

  async #sampleStats() {
    // fails until the torrent has joined the session
    const stats = await getStreamStats(this.#handleId, this.#fileIndex).catch(() => null);
    if (!stats) return;
    this.stats = stats;
    this.samples = [
      ...this.samples.slice(1 - SPEED_HISTORY),
      { down: stats.download_speed, up: stats.upload_speed },
    ];
  }

  async #readPieces() {
    const [only, ...others] = this.downloaded;
    const complete = only && others.length === 0 && only.end - only.start >= 0.999;
    if (complete) return;
    const ranges = await getPlayableRanges(this.#handleId, this.#fileIndex).catch(() => null);
    if (ranges) this.downloaded = ranges.map(([start, end]) => ({ start, end }));
  }
}

export function describeStreamError(error: string): string {
  return /not enough space|no space left|os error (112|28)\b/i.test(error)
    ? "Your disk is full, so the stream had to stop. Free up some space and try again."
    : `The stream stopped: ${error}`;
}
