import { connection } from '../offline/connection.svelte';
import { readSavedTitle } from '../offline/savedTitles';
import type { ChosenLogo, MediaItem, MediaType, TitleLogo } from '../types/tmdb';
import { loadImage, readPixels } from '../utils/colorUtils';
import { tmdbGet, getCorsImageUrl } from './tmdb';

// logos look equally big when they cover the same area, however wide or square they are
const LOGO_AREA = 7000;
const MAX_LOGO_WIDTH = 200;
const MAX_LOGO_HEIGHT = 68;

/** how wide to draw a logo, in pixels */
export function logoWidth(aspectRatio: number) {
  return Math.round(Math.min(Math.sqrt(LOGO_AREA * aspectRatio), MAX_LOGO_WIDTH, MAX_LOGO_HEIGHT * aspectRatio));
}

// one lookup per title for the whole session, shared by every tile showing it
const cache = new Map<string, Promise<ChosenLogo | null>>();

// the best first. null is for logos without words, and newer anime often only have a japanese one
const LANGUAGES = ['en', null, 'ja'];

function pickLogo(logos: TitleLogo[] | undefined): TitleLogo | null {
  const usable = (logos || []).filter((logo) => LANGUAGES.includes(logo.iso_639_1));
  usable.sort((a, b) =>
    LANGUAGES.indexOf(a.iso_639_1) - LANGUAGES.indexOf(b.iso_639_1) || (b.vote_average || 0) - (a.vote_average || 0));
  return usable[0] || null;
}

// many logos are black lettering for light backgrounds; those get drawn white over the art
async function isDarkLogo(path: string) {
  try {
    const data = readPixels(await loadImage(getCorsImageUrl(path, 'w185')));
    let total = 0;
    let weight = 0;
    for (let i = 0; i < data.length; i += 16) {
      const alpha = data[i + 3]! / 255;
      if (alpha < 0.5) continue;
      total += (0.2126 * data[i]! + 0.7152 * data[i + 1]! + 0.0722 * data[i + 2]!) * alpha;
      weight += alpha;
    }
    return weight > 0 && total / weight < 60;
  } catch {
    return false;
  }
}

// resolves to null when tmdb has no logo for the title in any of LANGUAGES
export function getTitleLogo(item: MediaItem): Promise<ChosenLogo | null> {
  const mediaType = item.media_type === 'movie' ? 'movie' : 'tv';
  const key = `${item.id}-${mediaType}`;
  const cached = cache.get(key);
  if (cached) return cached;
  if (connection.offline) return readSavedTitle(item.id, mediaType).then((saved) => saved?.logo ?? null);

  const lookup = findTitleLogo(mediaType, item.id).catch(() => {
    // let a later tile try again
    cache.delete(key);
    return null;
  });
  cache.set(key, lookup);
  return lookup;
}

export async function findTitleLogo(mediaType: MediaType, id: number): Promise<ChosenLogo | null> {
  const images = await tmdbGet<{ logos?: TitleLogo[] }>(`${mediaType}/${id}/images`, { include_image_language: LANGUAGES.map(String).join(',') });
  const logo = pickLogo(images.logos);
  if (!logo) return null;
  const { file_path, aspect_ratio } = logo;
  return { file_path, aspect_ratio, invert: await isDarkLogo(file_path) };
}
