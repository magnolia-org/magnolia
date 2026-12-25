import { listExtensions } from "../api/backend";
import { getTrackerPreference, setTrackerPreference } from "../stores/trackerPreference";
import type { SearchJob } from "../types/search";

export interface Tracker {
  id: string;
  name: string;
  isAnime: boolean;
}

export interface TrackerProgress {
  finished: boolean;
  /** every search on it failed */
  failed: boolean;
  found: number;
}

/** the trackers to search. none chosen means automatic, which goes by whether the title is anime */
export class TrackerChoice {
  installed = $state.raw<Tracker[]>([]);
  chosen = $state.raw<string[]>([]);

  async load() {
    try {
      const [chosen, extensions] = await Promise.all([getTrackerPreference(), listExtensions()]);
      this.installed = extensions
        .filter(({ enabled, manifest }) => enabled && manifest.type === "tracker")
        .map(({ id, manifest }) => ({
          id,
          name: manifest.tracker_name || manifest.name,
          isAnime: Boolean(manifest.is_anime),
        }));
      // a chosen extension may be gone or off by now
      this.chosen = chosen.filter((id) => this.installed.some((tracker) => tracker.id === id));
    } catch (error) {
      console.error("failed to load the trackers:", error);
    }
  }

  chooseAutomatic() {
    this.#choose([]);
  }

  chooseAll() {
    this.#choose(this.installed.map(({ id }) => id));
  }

  toggle(id: string) {
    this.#choose(this.chosen.includes(id) ? this.chosen.filter((other) => other !== id) : [...this.chosen, id]);
  }

  #choose(ids: string[]) {
    this.chosen = ids;
    setTrackerPreference(ids);
  }
}

/** a tracker runs several searches, so this sums them up */
export function progressByTracker(jobs: SearchJob[]): Map<string, TrackerProgress> {
  const progress = new Map<string, TrackerProgress>();
  for (const { tracker_id: id, status, count } of jobs) {
    const known = progress.get(id) ?? { finished: true, failed: true, found: 0 };
    progress.set(id, {
      finished: known.finished && status !== "running",
      failed: known.failed && status === "failed",
      found: known.found + count,
    });
  }
  return progress;
}
