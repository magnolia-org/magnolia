import { untrack } from "svelte";
import { connection } from "../offline/connection.svelte";
import { savedImageUrl } from "../offline/savedImages";
import type { MediaDetails, MediaItem, PagedResults, SeasonDetails } from "../types/tmdb";

const TMDB_BASE_URL = 'https://api.themoviedb.org/3';
const TMDB_IMAGE_BASE_URL = 'https://image.tmdb.org/t/p';
const TOKEN_ENDPOINT = 'https://magnoliatmdb.wyziemagnolia.workers.dev/tmdb-proxy';

// every request asks for english titles and overviews, falling back to the original when tmdb has none
const LANGUAGE = 'en-US';

interface ExternalIds {
  imdb_id?: string | null;
  tvdb_id?: number | null;
}

let cachedToken: string | null = null;

/** like `fetch`, but fails right away while offline */
async function request(url: string, options?: RequestInit): Promise<Response> {
  if (untrack(() => connection.offline)) throw new Error("magnolia is offline");
  try {
    return await fetch(url, options);
  } catch (error) {
    connection.check();
    throw error;
  }
}

async function getBearerToken(): Promise<string> {
  if (cachedToken) {
    return cachedToken;
  }

  try {
    const response = await request(TOKEN_ENDPOINT);
    const data: { token?: string } = await response.json();
    if (data.token) {
      cachedToken = data.token;
      return data.token;
    }
    throw new Error('no token in response');
  } catch (error) {
    console.error('failed to fetch bearer token:', error);
    throw error;
  }
}

async function getHeaders() {
  const token = await getBearerToken();
  return {
    'Authorization': `Bearer ${token}`,
    'Content-Type': 'application/json;charset=utf-8'
  };
}

export type TmdbParams = Record<string, string | number | null | undefined>;

export async function tmdbGet<T>(path: string, params: TmdbParams = {}): Promise<T> {
  const query = new URLSearchParams({ language: LANGUAGE });
  for (const [key, value] of Object.entries(params)) {
    if (value !== undefined && value !== null && value !== '') query.set(key, String(value));
  }
  const url = `${TMDB_BASE_URL}/${path}?${query}`;

  let response = await request(url, { headers: await getHeaders() });
  if (response.status === 401) {
    // the proxy rotates tokens, so drop the cached one and retry once
    cachedToken = null;
    response = await request(url, { headers: await getHeaders() });
  }
  return response.json();
}

export function getImageUrl(path: string | null | undefined, size = 'w500') {
  if (!path) return null;
  if (connection.offline) return savedImageUrl(path, size);
  return `${TMDB_IMAGE_BASE_URL}/${size}${path}`;
}

// for canvas color reads: a plain <img> of the same url poisons the cache and the cors load fails,
// so the query string keeps cors loads in their own cache entry
export function getCorsImageUrl(path: string | null | undefined, size = 'w500') {
  const url = getImageUrl(path, size);
  return url ? `${url}?cors=1` : null;
}

export function getMovieDetails(movieId: number) {
  return tmdbGet<MediaDetails>(`movie/${movieId}`, {
    append_to_response: 'credits,videos,images,similar,keywords,recommendations',
    include_image_language: 'en,null',
  });
}

export function getTVDetails(tvId: number) {
  return tmdbGet<MediaDetails>(`tv/${tvId}`, {
    append_to_response: 'credits,videos,images,similar,aggregate_credits,keywords,recommendations',
    include_image_language: 'en,null',
  });
}

export function getSeasonDetails(tvId: number, seasonNumber: number) {
  return tmdbGet<SeasonDetails>(`tv/${tvId}/season/${seasonNumber}`);
}

export function searchMulti(query: string, page = 1) {
  return tmdbGet<PagedResults<MediaItem>>('search/multi', { query, page });
}

export function getMovieRecommendations(movieId: number, page = 1) {
  return tmdbGet<PagedResults<MediaItem>>(`movie/${movieId}/recommendations`, { page });
}

export function getTVRecommendations(tvId: number, page = 1) {
  return tmdbGet<PagedResults<MediaItem>>(`tv/${tvId}/recommendations`, { page });
}

export function getMovieExternalIds(movieId: number) {
  return tmdbGet<ExternalIds>(`movie/${movieId}/external_ids`);
}

export function getTVExternalIds(tvId: number) {
  return tmdbGet<ExternalIds>(`tv/${tvId}/external_ids`);
}

export function getEpisodeExternalIds(tvId: number, season: number, episode: number) {
  return tmdbGet<ExternalIds>(`tv/${tvId}/season/${season}/episode/${episode}/external_ids`);
}

export function getPersonCredits(personId: number) {
  return tmdbGet<{ cast?: MediaItem[]; crew?: MediaItem[] }>(`person/${personId}/combined_credits`);
}
