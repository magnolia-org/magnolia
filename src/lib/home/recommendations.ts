import { fetchBrowseList, isEnglishFriendly, isReleased } from "../api/browseLists";
import { getMovieRecommendations, getTVRecommendations } from "../api/tmdb";
import type { MediaItem } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";
import { mediaTitle, mediaTypeOf } from "../utils/media";

export interface Recommendation {
  key: string;
  item: MediaItem;
  /** like "Because you watched Arcane" */
  reason: string;
  /** how often a shuffle should bring it up */
  weight: number;
}

/** a title the picks are based on */
export interface Seed {
  key: string;
  item: MediaItem;
  from: "history" | "list";
}

const MAX_SEEDS = 8;
const MAX_PICKS = 30;
const MIN_VOTES = 50;
// each further seed counts this much less than the one before
const SEED_FALLOFF = 0.08;

function keyOf(item: MediaItem): string {
  return titleKey(item.id, mediaTypeOf(item));
}

/** recent history and my list take turns, so both shape the picks */
export function pickSeeds(myList: MediaItem[], history: MediaItem[]): Seed[] {
  const seeds = new Map<string, Seed>();
  for (let i = 0; i < Math.max(myList.length, history.length); i++) {
    for (const [item, from] of [[history[i], "history"], [myList[i], "list"]] as const) {
      if (item && !seeds.has(keyOf(item))) seeds.set(keyOf(item), { key: keyOf(item), item, from });
    }
  }
  return [...seeds.values()].slice(0, MAX_SEEDS);
}

/** picks based on `seeds`, best first. titles several seeds agree on rise to the top */
export async function recommendFrom(seeds: Seed[], known: MediaItem[]): Promise<Recommendation[]> {
  const knownKeys = new Set(known.map(keyOf));
  const picks = new Map<string, Recommendation & { bestScore: number }>();

  const lists = await Promise.allSettled(seeds.map(loadRecommended));
  lists.forEach((list, seedIndex) => {
    if (list.status === "rejected") return console.error("failed to load recommendations:", list.reason);
    const seed = seeds[seedIndex]!;
    list.value.forEach((item, rank) => {
      const key = keyOf(item);
      if (knownKeys.has(key) || !isWorthShowing(item, seed)) return;
      const score = (1 - seedIndex * SEED_FALLOFF) / Math.sqrt(rank + 1);
      const pick = picks.get(key) ?? { key, item, reason: "", weight: 0, bestScore: 0 };
      pick.weight += score;
      if (score > pick.bestScore) {
        pick.bestScore = score;
        pick.reason = reasonFor(seed);
      }
      picks.set(key, pick);
    });
  });

  return [...picks.values()]
    .map((pick) => ({ ...pick, weight: pick.weight * ratingFactor(pick.item) }))
    .sort((a, b) => b.weight - a.weight)
    .slice(0, MAX_PICKS);
}

/** for when there is nothing to base recommendations on yet */
export async function recommendTrending(): Promise<Recommendation[]> {
  const { results } = await fetchBrowseList({ category: "trending" });
  return results
    .filter((item) => item.backdrop_path && item.overview)
    .map((item) => ({ key: keyOf(item), item, reason: "Trending today", weight: 1 }));
}

/** a random choice without repeats, where heavier picks come up more often but not always */
export function drawPicks(pool: Recommendation[], count: number): Recommendation[] {
  return pool
    .map((pick) => ({ pick, order: Math.random() ** (1 / Math.max(pick.weight, 0.01)) }))
    .sort((a, b) => b.order - a.order)
    .slice(0, count)
    .map(({ pick }) => pick);
}

async function loadRecommended({ item }: Seed): Promise<MediaItem[]> {
  const mediaType = mediaTypeOf(item);
  const load = mediaType === "movie" ? getMovieRecommendations : getTVRecommendations;
  const { results } = await load(item.id);
  return (results ?? []).map((result) => ({ ...result, media_type: result.media_type ?? mediaType }));
}

function isWorthShowing(item: MediaItem, seed: Seed): boolean {
  if (!item.backdrop_path || !item.overview || (item.vote_count ?? 0) < MIN_VOTES || !isReleased(item)) return false;
  // other languages only follow from a seed in the same one, like a korean drama in my list
  return isEnglishFriendly(item) || item.original_language === seed.item.original_language;
}

function reasonFor({ item, from }: Seed): string {
  return from === "history" ? `Because you watched ${mediaTitle(item)}` : `Because ${mediaTitle(item)} is in your list`;
}

/** 0.6 for an unrated title, up to 1 for the best rated ones */
function ratingFactor(item: MediaItem): number {
  return 0.6 + (0.4 * Math.min(item.vote_average ?? 0, 9)) / 9;
}
