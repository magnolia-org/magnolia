import { getSavedTitle } from "../api/backend";
import { getMovieDetails, getSeasonDetails, getTVDetails } from "../api/tmdb";
import type { SavedTitle } from "../types/downloads";
import type { MediaDetails, MediaType, SeasonDetails } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";
import { connection } from "./connection.svelte";

/** a connection that leads nowhere can take minutes to fail, which nobody waits for */
const PATIENCE_MS = 5000;

export interface LoadedTitle {
  details: MediaDetails;
  /** true when it comes from the disk, where it may be out of date */
  saved: boolean;
}

export async function loadTitleDetails(id: number, mediaType: MediaType): Promise<LoadedTitle> {
  const { value, saved } = await withFallback(
    () => fetchTitleDetails(id, mediaType),
    id,
    mediaType,
    (title) => title.details,
  );
  return { details: value, saved };
}

export async function loadSeason(showId: number, season: number): Promise<SeasonDetails> {
  const { value } = await withFallback(
    () => fetchSeason(showId, season),
    showId,
    "tv",
    (title) => title.seasons[season],
  );
  return value;
}

export async function fetchTitleDetails(id: number, mediaType: MediaType): Promise<MediaDetails> {
  const details = await (mediaType === "movie" ? getMovieDetails(id) : getTVDetails(id));
  if (!details?.id) throw new Error("tmdb sent no details");
  return details;
}

export async function fetchSeason(showId: number, season: number): Promise<SeasonDetails> {
  const details = await getSeasonDetails(showId, season);
  if (!Array.isArray(details?.episodes)) throw new Error("tmdb sent no episodes");
  return details;
}

/** what was read last, since a title's seasons are asked for one after another */
const read = new Map<string, Promise<SavedTitle | null>>();

/** what is kept of a downloaded title, null for any other */
export function readSavedTitle(id: number, mediaType: MediaType): Promise<SavedTitle | null> {
  const key = titleKey(id, mediaType);
  const known = read.get(key);
  if (known) return known;
  const title = getSavedTitle(id, mediaType).catch(() => null);
  read.set(key, title);
  title.then((found) => found ?? read.delete(key));
  return title;
}

export function forgetSavedTitles() {
  read.clear();
}

/** what was saved with the title's downloads stands in when tmdb can't be reached */
async function withFallback<T>(
  load: () => Promise<T>,
  id: number,
  mediaType: MediaType,
  pick: (saved: SavedTitle) => T | undefined,
): Promise<{ value: T; saved: boolean }> {
  const online = load();
  const tooLate = new Promise<null>((resolve) => setTimeout(resolve, connection.offline ? 0 : PATIENCE_MS, null));
  const first = await Promise.race([online, tooLate]).catch(() => null);
  if (first !== null) return { value: first, saved: false };
  const title = await readSavedTitle(id, mediaType);
  const value = title && pick(title);
  return value ? { value, saved: true } : { value: await online, saved: false };
}
