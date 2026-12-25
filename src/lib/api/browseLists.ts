import type { MediaItem, MediaType, PagedResults, Tag } from '../types/tmdb';
import { tmdbGet, getPersonCredits, type TmdbParams } from './tmdb';

type MediaPage = PagedResults<MediaItem>;
type ListLoader = (pageNumber: number) => Promise<MediaPage>;

const DAY_MS = 24 * 60 * 60 * 1000;
const ANIMATION_GENRE = 16;

// kids, news, reality, soap and talk shows crowd tmdb's tv lists without being worth streaming
const TV_NOISE_GENRES = '10762,10763,10764,10766,10767';

function isoDate(offsetDays = 0) {
  return new Date(Date.now() + offsetDays * DAY_MS).toISOString().slice(0, 10);
}

function genreIds(item: MediaItem): number[] {
  return item.genre_ids || item.genres?.map((genre: Tag) => genre.id) || [];
}

export function isAnime(item: MediaItem) {
  return item.original_language === 'ja' && genreIds(item).includes(ANIMATION_GENRE);
}

// the home lists are built around english titles plus anime, which is what the trackers carry best
export function isEnglishFriendly(item: MediaItem) {
  return item.original_language === 'en' || isAnime(item);
}

export function isReleased(item: MediaItem) {
  const date = item.release_date || item.first_air_date;
  return !!date && date <= isoDate();
}

function withType(results: MediaItem[] | undefined, mediaType: MediaType): MediaItem[] {
  return (results || []).map((item) => (item.media_type ? item : { ...item, media_type: mediaType }));
}

function page(response: MediaPage | undefined, results: MediaItem[]): MediaPage {
  return { results, total_pages: Math.min(response?.total_pages || 1, 500) };
}

// params is a function so date windows are worked out when the list loads, not at import
function discover(mediaType: MediaType, params: () => TmdbParams): ListLoader {
  return async (pageNumber) => {
    const response = await tmdbGet<MediaPage>(`discover/${mediaType}`, { ...params(), page: pageNumber });
    return page(response, withType(response?.results, mediaType));
  };
}

function trending(mediaType: 'all' | 'tv', timeWindow: 'day' | 'week', keep: (item: MediaItem) => boolean): ListLoader {
  return async (pageNumber) => {
    const response = await tmdbGet<MediaPage>(`trending/${mediaType}/${timeWindow}`, { page: pageNumber });
    const results = withType(response?.results, 'tv').filter(
      (item) =>
        (item.media_type === 'movie' || item.media_type === 'tv') &&
        isReleased(item) &&
        (item.vote_count || 0) >= 10 &&
        keep(item),
    );
    return page(response, results);
  };
}

const LISTS: Record<string, ListLoader> = {
  trending: trending('all', 'day', isEnglishFriendly),

  trending_shows: trending('tv', 'week', (item) => {
    const noise = TV_NOISE_GENRES.split(',').map(Number);
    return item.original_language === 'en' && !genreIds(item).some((id) => noise.includes(id));
  }),

  // recent digital and physical releases in the us, the ones that actually have good sources
  new_releases: discover('movie', () => ({
    region: 'US',
    with_release_type: '4|5',
    'release_date.gte': isoDate(-90),
    'release_date.lte': isoDate(),
    with_original_language: 'en',
    'vote_count.gte': 20,
    sort_by: 'popularity.desc',
  })),

  popular_movies: discover('movie', () => ({
    with_original_language: 'en',
    'primary_release_date.gte': isoDate(-365),
    'primary_release_date.lte': isoDate(),
    'vote_count.gte': 100,
    sort_by: 'popularity.desc',
  })),

  top_movies: discover('movie', () => ({
    with_original_language: 'en',
    without_genres: '99,10770',
    'vote_count.gte': 3000,
    sort_by: 'vote_average.desc',
  })),

  top_shows: discover('tv', () => ({
    with_original_language: 'en',
    without_genres: `${TV_NOISE_GENRES},99`,
    'vote_count.gte': 1000,
    sort_by: 'vote_average.desc',
  })),

  airing_anime: discover('tv', () => ({
    with_genres: ANIMATION_GENRE,
    with_original_language: 'ja',
    without_genres: '10762',
    'air_date.gte': isoDate(-7),
    'air_date.lte': isoDate(7),
    'vote_count.gte': 20,
    sort_by: 'popularity.desc',
  })),

  popular_anime: discover('tv', () => ({
    with_genres: ANIMATION_GENRE,
    with_original_language: 'ja',
    without_genres: '10762',
    'vote_count.gte': 200,
    sort_by: 'popularity.desc',
  })),

  top_anime: discover('tv', () => ({
    with_genres: ANIMATION_GENRE,
    with_original_language: 'ja',
    'vote_count.gte': 500,
    sort_by: 'vote_average.desc',
  })),

  anime_movies: discover('movie', () => ({
    with_genres: ANIMATION_GENRE,
    with_original_language: 'ja',
    'vote_count.gte': 100,
    sort_by: 'popularity.desc',
  })),
};

export const HOME_ROWS = [
  { category: 'trending', title: 'Trending today' },
  { category: 'new_releases', title: 'New releases' },
  { category: 'trending_shows', title: 'Trending shows' },
  { category: 'popular_movies', title: 'Popular movies' },
  { category: 'airing_anime', title: 'Airing anime' },
  { category: 'popular_anime', title: 'Popular anime' },
  { category: 'top_movies', title: 'Top rated movies' },
  { category: 'top_shows', title: 'Top rated shows' },
  { category: 'anime_movies', title: 'Anime movies' },
  { category: 'top_anime', title: 'Top rated anime' },
];

// genre and keyword pages cover both movies and shows, merged by popularity
async function fetchTagList(category: string, filterId: number | null, type: string, pageNumber: number): Promise<MediaPage> {
  const params: TmdbParams = { page: pageNumber, sort_by: 'popularity.desc', 'vote_count.gte': 10 };
  if (category === 'discover_by_genre') {
    params.with_genres = String(filterId ?? '');
  } else {
    params.with_keywords = String(filterId ?? '');
  }

  const types: MediaType[] = type === 'movie' || type === 'tv' ? [type] : ['movie', 'tv'];
  const responses = await Promise.all(types.map((t) => tmdbGet<MediaPage>(`discover/${t}`, params)));
  const results = responses
    .flatMap((response, i) => withType(response?.results, types[i] ?? 'movie'))
    .sort((a, b) => (b.popularity || 0) - (a.popularity || 0));
  return { results, total_pages: Math.max(...responses.map((r) => r?.total_pages || 1)) };
}

// a person's filmography, without talk show and news appearances or playing themselves
async function fetchPersonList(personId: number): Promise<MediaPage> {
  const credits = await getPersonCredits(personId);
  const noise = [10763, 10764, 10767];
  const seen = new Set<string>();
  const results = [...(credits?.cast || []), ...(credits?.crew || [])]
    .filter((item) => item.media_type === 'movie' || item.media_type === 'tv')
    .filter((item) => item.poster_path && !genreIds(item).some((id) => noise.includes(id)))
    .filter((item) => !/\b(self|himself|herself|themselves)\b/i.test(item.character || ''))
    .filter((item) => {
      const key = `${item.id}-${item.media_type}`;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    })
    .sort((a, b) => (b.vote_count || 0) - (a.vote_count || 0));
  return { results, total_pages: 1 };
}

export interface BrowseRequest {
  category: string;
  type?: string;
  filterId?: number | null;
  page?: number;
}

export async function fetchBrowseList({ category, type = 'all', filterId = null, page: pageNumber = 1 }: BrowseRequest): Promise<MediaPage> {
  if (category === 'discover_by_genre' || category === 'discover_by_keyword') {
    return fetchTagList(category, filterId, type, pageNumber);
  }
  if (category === 'person') {
    if (filterId === null) throw new Error('a person list needs an id');
    return fetchPersonList(filterId);
  }
  const list = LISTS[category];
  if (!list) throw new Error(`unknown list: ${category}`);
  return list(pageNumber);
}
