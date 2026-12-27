import { connection } from "../offline/connection.svelte";
import { library } from "../offline/library.svelte";
import type { MediaItem } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";
import { mediaTypeOf } from "../utils/media";
import { findShorterQuery, findTitles } from "./findTitles";
import { RecentTitles } from "./recentTitles.svelte";

const TYPING_PAUSE_MS = 150;

type Outcome = "none" | "found" | "nothing" | "failed";

/** what was typed, what it found and which row is highlighted */
export class TitleSearch {
  readonly recent = new RecentTitles();
  query = $state("");
  /** how the last finished search went. it stays up while the next one runs */
  outcome = $state<Outcome>("none");
  /** the query `outcome` belongs to */
  searchedQuery = $state("");
  shorterQuery = $state<string | null>(null);
  running = $state(false);
  highlighted = $state(-1);
  #results = $state.raw<MediaItem[]>([]);
  #page = 1;
  #totalPages = 1;
  #loadingMore = false;
  #typingTimer: ReturnType<typeof setTimeout> | undefined;
  /** changes with every edit, so answers to an older query are dropped */
  #edit = 0;

  get showsRecent() {
    return this.query.trim() === "";
  }

  /** the rows the arrow keys move through */
  get rows(): MediaItem[] {
    if (!this.showsRecent) return this.#results;
    return connection.offline ? this.recent.items.filter((title) => library.find(title)) : this.recent.items;
  }

  get hasMore() {
    return !this.showsRecent && this.#page < this.#totalPages;
  }

  type(query: string) {
    this.query = query;
    this.#edit++;
    clearTimeout(this.#typingTimer);
    this.running = !this.showsRecent;
    if (this.running) {
      this.#typingTimer = setTimeout(() => this.#run(), TYPING_PAUSE_MS);
    } else {
      this.#finish("none", []);
    }
  }

  retry() {
    this.type(this.query);
  }

  moveHighlight(step: 1 | -1) {
    // a fresh list of recent titles has nothing highlighted, and either key enters it
    const start = this.highlighted < 0 && step < 0 ? 0 : this.highlighted;
    const count = this.rows.length;
    if (count > 0) this.highlighted = (start + step + count) % count;
  }

  async loadMore() {
    if (this.#loadingMore || this.running || !this.hasMore) return;
    const edit = this.#edit;
    this.#loadingMore = true;
    try {
      const { titles } = await findTitles(this.searchedQuery, this.#page + 1);
      if (edit !== this.#edit) return;
      this.#page++;
      this.#results = withoutRepeats([...this.#results, ...titles]);
    } catch (error) {
      console.error("failed to load more search results:", error);
    } finally {
      this.#loadingMore = false;
    }
  }

  async #run() {
    const edit = this.#edit;
    const query = this.query.trim();
    try {
      const { titles, totalPages } = await findTitles(query);
      if (edit !== this.#edit) return;
      this.searchedQuery = query;
      this.#page = 1;
      this.#totalPages = totalPages;
      const byPopularity = titles.toSorted((a, b) => (b.popularity ?? 0) - (a.popularity ?? 0));
      this.#finish(titles.length > 0 ? "found" : "nothing", withoutRepeats(byPopularity));
      if (titles.length === 0) await this.#suggestShorterQuery(query, edit);
    } catch (error) {
      console.error("search failed:", error);
      if (edit === this.#edit && this.running) this.#finish("failed", []);
    }
  }

  async #suggestShorterQuery(query: string, edit: number) {
    const shorter = await findShorterQuery(query);
    if (edit === this.#edit) this.shorterQuery = shorter;
  }

  #finish(outcome: Outcome, results: MediaItem[]) {
    this.running = false;
    this.outcome = outcome;
    this.shorterQuery = null;
    this.#results = results;
    this.highlighted = results.length > 0 ? 0 : -1;
  }
}

/** tmdb can list a title on two pages when its order shifts in between */
function withoutRepeats(titles: MediaItem[]): MediaItem[] {
  return [...new Map(titles.map((title) => [titleKey(title.id, mediaTypeOf(title)), title])).values()];
}
