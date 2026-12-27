import { listen } from "@tauri-apps/api/event";
import { getDownloads, keepDownloads, pauseDownloads, removeDownloads, resumeDownloads } from "../api/backend";
import type { Download } from "../types/downloads";
import type { MediaType } from "../types/tmdb";
import { episodeKey, titleKey } from "../utils/episodeKeys";

function hasSource({ state }: Download): boolean {
  return state !== "unsourced";
}

export function isUnfinished(download: Download): boolean {
  return hasSource(download) && download.state !== "done";
}

/** a copy of the backend's downloads, which it sends again whenever one of them moves */
class DownloadStore {
  all = $state.raw<Download[]>([]);
  /** whether the menu in the title bar is open */
  menuOpen = $state(false);

  readonly #byId = $derived(new Map(this.all.filter(hasSource).map((download) => [download.id, download])));
  readonly unfinished = $derived(this.all.filter(isUnfinished));
  readonly finished = $derived(this.all.filter(({ state }) => state === "done"));
  /** neither paused nor failed */
  readonly running = $derived(this.unfinished.filter(({ state }) => state === "queued"));

  constructor() {
    this.#connect();
  }

  /** leaves out those that need a source, since there is nothing of them yet */
  find(mediaId: number, mediaType: MediaType, season: number, episode: number): Download | undefined {
    return this.#byId.get(mediaType === "movie" ? titleKey(mediaId, mediaType) : episodeKey(mediaId, season, episode));
  }

  pause(downloads: Download[]) {
    return this.#change(pauseDownloads, downloads);
  }

  /** also tries failed ones again */
  resume(downloads: Download[]) {
    return this.#change(resumeDownloads, downloads);
  }

  /** watched ones that were to be deleted stay */
  keep(downloads: Download[]) {
    return this.#change(keepDownloads, downloads);
  }

  /** cancels unfinished ones and deletes the files of the others */
  remove(downloads: Download[]) {
    return this.#change(removeDownloads, downloads);
  }

  async #connect() {
    try {
      await listen<Download[]>("downloads-changed", ({ payload }) => (this.all = payload));
      this.all = (await getDownloads()) ?? [];
    } catch (error) {
      console.error("failed to load the downloads:", error);
    }
  }

  async #change(change: (ids: string[]) => Promise<void>, downloads: Download[]) {
    try {
      await change(downloads.map(({ id }) => id));
    } catch (error) {
      console.error("failed to change the downloads:", error);
    }
  }
}

export const downloads = new DownloadStore();
