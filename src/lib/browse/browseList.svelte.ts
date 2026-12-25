import { fetchBrowseList } from "../api/browseLists";
import type { BrowsePage } from "../types/navigation";
import type { MediaItem } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";
import { mediaTypeOf } from "../utils/media";

/** the titles of a browse page, loaded one page after another */
export class BrowseList {
  items = $state.raw<MediaItem[]>([]);
  loading = $state(false);
  failed = $state(false);
  hasMore = $state(true);
  #source: BrowsePage;
  #page = 0;

  constructor(source: BrowsePage) {
    this.#source = source;
    if (source.customItems) {
      this.items = source.customItems;
      this.hasMore = false;
    }
  }

  async loadMore() {
    const { category, type, filterId } = this.#source;
    if (this.loading || !this.hasMore || !category) return;
    this.loading = true;
    this.failed = false;
    try {
      const { results, total_pages } = await fetchBrowseList({ category, type, filterId, page: this.#page + 1 });
      this.#page++;
      this.hasMore = this.#page < total_pages;
      this.#add(results);
    } catch (error) {
      console.error("failed to load the list:", error);
      this.failed = true;
    } finally {
      this.loading = false;
    }
  }

  /** tmdb can list a title on two pages when its order shifts in between */
  #add(titles: MediaItem[]) {
    const byKey = new Map([...this.items, ...titles].map((item) => [titleKey(item.id, mediaTypeOf(item)), item]));
    this.items = [...byKey.values()];
  }
}
