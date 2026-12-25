import type { MediaItem } from "../types/tmdb";

const STORAGE_KEY = "recentSearches";
const MAX_TITLES = 5;

/** the titles last opened from the search, newest first */
export class RecentTitles {
  items = $state.raw<MediaItem[]>(readStored());

  add(title: MediaItem) {
    const others = this.items.filter((item) => item.id !== title.id || item.media_type !== title.media_type);
    this.items = [title, ...others].slice(0, MAX_TITLES);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(this.items));
  }

  clear() {
    this.items = [];
    localStorage.removeItem(STORAGE_KEY);
  }
}

function readStored(): MediaItem[] {
  try {
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    return Array.isArray(stored) ? stored : [];
  } catch {
    return [];
  }
}
