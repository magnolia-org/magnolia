import { get } from "svelte/store";
import { tmdbGet } from "../api/tmdb";
import { myListStore } from "../stores/listStore";
import { watchHistoryStore } from "../stores/watchHistoryStore";
import type { MediaItem } from "../types/tmdb";

/** posters of what you watched, then of your list, then of what is trending */
export async function collectCovers(count: number): Promise<string[]> {
  const covers = new Set<string>();
  const add = (items: MediaItem[]) => {
    for (const { poster_path } of items) if (poster_path && covers.size < count) covers.add(poster_path);
  };

  add(get(watchHistoryStore));
  add(get(myListStore));
  if (covers.size < count) {
    const trending = await tmdbGet<{ results: MediaItem[] }>("trending/all/week").catch(() => null);
    add(trending?.results ?? []);
  }
  return [...covers];
}
