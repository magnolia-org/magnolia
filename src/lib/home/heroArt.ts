import { getCorsImageUrl, getImageUrl } from "../api/tmdb";
import type { MediaItem } from "../types/tmdb";
import { extractGroundColor } from "../utils/colorUtils";
import { preloadImage } from "../utils/preloadImage";

const DEFAULT_GROUND_COLOR = "#1a1a1a";
// a slow image doesn't hold up the next title for longer than this
const MAX_ART_WAIT_MS = 1500;

interface Art {
  color: Promise<string | null>;
  loaded: Promise<unknown>;
}

/** kept, so going through the deck quickly doesn't wait for the same artwork again */
const artwork = new Map<string, Art>();

export function loadArt({ backdrop_path, poster_path }: MediaItem): Art {
  const id = `${backdrop_path} ${poster_path}`;
  const known = artwork.get(id);
  if (known) return known;
  const color = extractGroundColor(getCorsImageUrl(backdrop_path, "w300")!).catch(() => {
    // try again the next time
    artwork.delete(id);
    return null;
  });
  const images = [getImageUrl(backdrop_path, "w1280"), getImageUrl(poster_path, "w500")].filter((url) => url !== null);
  const art = { color, loaded: Promise.all([color, ...images.map(preloadImage)]) };
  artwork.set(id, art);
  return art;
}

/** loads the artwork ahead of showing it, and resolves to the color that goes with it */
export async function prepareArt(item: MediaItem): Promise<string> {
  const { color, loaded } = loadArt(item);
  const timeout = new Promise<null>((resolve) => setTimeout(resolve, MAX_ART_WAIT_MS, null));
  await Promise.race([loaded, timeout]);
  return (await Promise.race([color, timeout])) ?? DEFAULT_GROUND_COLOR;
}
