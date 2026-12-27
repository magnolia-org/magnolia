import { searchMulti } from "../api/tmdb";
import { connection } from "../offline/connection.svelte";
import { library } from "../offline/library.svelte";
import type { MediaItem } from "../types/tmdb";

export interface TitleMatches {
  titles: MediaItem[];
  totalPages: number;
}

const MAX_SHORTER_QUERIES = 4;

export async function findTitles(query: string, page = 1): Promise<TitleMatches> {
  if (connection.offline) return { titles: library.search(query), totalPages: 1 };
  const response = await searchMulti(query, page);
  // tmdb describes its errors in a body without results
  if (!response.results) throw new Error(`no search results in the answer for "${query}"`);
  // the search covers people too
  const titles = response.results.filter((item) => item.media_type === "movie" || item.media_type === "tv");
  return { titles, totalPages: response.total_pages };
}

/** drops words off the end of `query` until something matches */
export async function findShorterQuery(query: string): Promise<string | null> {
  const words = query.split(/\s+/);
  for (let dropped = 1; dropped <= MAX_SHORTER_QUERIES && dropped < words.length; dropped++) {
    const shorter = words.slice(0, -dropped).join(" ");
    if ((await findTitles(shorter)).titles.length > 0) return shorter;
  }
  return null;
}
