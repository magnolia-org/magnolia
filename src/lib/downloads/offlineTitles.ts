import { getSavedTitle } from "../api/backend";
import { getMovieDetails, getSeasonDetails, getTVDetails } from "../api/tmdb";
import type { SavedTitle } from "../types/downloads";
import type { MediaDetails, MediaType, SeasonDetails } from "../types/tmdb";

/** a connection that leads nowhere can take minutes to fail, which nobody waits for */
const PATIENCE_MS = 5000;

export function loadTitleDetails(id: number, mediaType: MediaType): Promise<MediaDetails> {
  return withFallback(
    async () => {
      const details = await (mediaType === "movie" ? getMovieDetails(id) : getTVDetails(id));
      if (!details?.id) throw new Error("tmdb sent no details");
      return details;
    },
    id,
    mediaType,
    (saved) => saved.details,
  );
}

export function loadSeason(showId: number, season: number): Promise<SeasonDetails> {
  return withFallback(
    async () => {
      const details = await getSeasonDetails(showId, season);
      if (!Array.isArray(details?.episodes)) throw new Error("tmdb sent no episodes");
      return details;
    },
    showId,
    "tv",
    (saved) => saved.seasons[season],
  );
}

/** what was saved with the title's downloads stands in when tmdb can't be reached */
async function withFallback<T>(
  load: () => Promise<T>,
  id: number,
  mediaType: MediaType,
  pick: (saved: SavedTitle) => T | undefined,
): Promise<T> {
  const online = load();
  const tooLate = new Promise<null>((resolve) => setTimeout(resolve, PATIENCE_MS, null));
  const first = await Promise.race([online, tooLate]).catch(() => null);
  if (first !== null) return first;
  const saved = await getSavedTitle(id, mediaType).catch(() => null);
  return (saved && pick(saved)) || online;
}
