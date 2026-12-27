import { fromStore } from "svelte/store";
import { groupByTitle } from "../downloads/downloadGroups";
import { downloads } from "../downloads/downloadStore.svelte";
import { watchHistoryStore } from "../stores/watchHistoryStore";
import { watchProgressStore } from "../stores/watchProgressStore";
import type { WatchProgressEntry } from "../types/backend";
import type { Download } from "../types/downloads";
import type { MediaDetails, MediaItem, MediaType } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";
import { plural } from "../utils/format";
import { mediaTitle, mediaTypeOf } from "../utils/media";
import { nextDownload } from "./nextDownload";
import { readSavedTitle } from "./savedTitles";

/** a movie or show that can be watched offline */
export interface OfflineTitle {
  key: string;
  media: MediaDetails;
  mediaType: MediaType;
  episodeCount: number;
  /** what play starts */
  next: Download;
  progress: WatchProgressEntry | undefined;
}

const history = fromStore(watchHistoryStore);
const progress = fromStore(watchProgressStore);

/** the titles that can be watched offline */
class OfflineLibrary {
  /** saved details by title, which know more than the downloads do. null when there are none */
  #details = $state.raw<Record<string, MediaDetails | null>>({});

  /** last watched first, then the largest */
  readonly titles = $derived.by(() => {
    const watched = history.current.map((item) => titleKey(item.id, mediaTypeOf(item)));
    const place = ({ key }: OfflineTitle) => (watched.includes(key) ? watched.indexOf(key) : watched.length);
    return groupByTitle(downloads.finished)
      .map(({ key, media, mediaType, finished }): OfflineTitle => {
        const next = nextDownload(media.id, mediaType, progress.current) ?? finished[0]!;
        return {
          key,
          media: { ...media, ...this.#details[key], media_type: mediaType },
          mediaType,
          episodeCount: finished.length,
          next,
          progress: progress.current[next.id],
        };
      })
      .sort((a, b) => place(a) - place(b));
  });

  get detailsLoaded() {
    return this.titles.every(({ key }) => key in this.#details);
  }

  find(media: MediaItem): OfflineTitle | undefined {
    const key = titleKey(media.id, mediaTypeOf(media));
    return this.titles.find((title) => title.key === key);
  }

  search(query: string): MediaItem[] {
    const words = query.toLowerCase().split(/\s+/);
    return this.titles
      .map(({ media }) => media)
      .filter((media) => words.every((word) => mediaTitle(media).toLowerCase().includes(word)));
  }

  async loadDetails() {
    const loads = this.titles.map(async ({ key, media, mediaType }) => {
      const saved = await readSavedTitle(media.id, mediaType);
      return [key, saved?.details ?? null] as const;
    });
    this.#details = Object.fromEntries(await Promise.all(loads));
  }
}

export const library = new OfflineLibrary();

/** like "Movie" or "4 episodes" */
export function countLabel({ mediaType, episodeCount }: OfflineTitle): string {
  return mediaType === "movie" ? "Movie" : plural(episodeCount, "episode");
}
