import { startDownloads } from "../api/backend";
import { saveMissingTitles } from "../offline/saveTitles";
import { settings } from "../stores/settingsStore.svelte";
import type { EpisodeTarget } from "../title/playTarget";
import type { TitleState } from "../title/titleState.svelte";
import type { EpisodeToDownload } from "../types/downloads";
import type { MediaDetails, MediaItem, MediaType } from "../types/tmdb";
import { sizeLimit } from "./sizeLimit";

// a saved source close to the limit is not worth asking about again
const SAVED_SOURCE_LEEWAY = 1.25;

interface RequestOptions {
  /** torrents the user just picked for this */
  pickedMagnets?: string[];
  /** nobody is there to pick, so sources saved for playing are used, and episodes without one are listed for later */
  unattended?: boolean;
}

/** downloads what a source was picked for, and returns the episodes that still need one */
export async function requestDownload(
  title: TitleState,
  targets: EpisodeTarget[],
  { pickedMagnets = [], unattended = false }: RequestOptions = {},
): Promise<EpisodeTarget[]> {
  const { details, mediaType } = title;
  if (!details) return [];
  const missing = await startDownloads({
    media: listItem(details, mediaType),
    mediaId: title.media.id,
    mediaType,
    episodes: targets.map((target) => describe(title, target)),
    pickedMagnets,
    unattended,
  });
  saveMissingTitles();
  return missing;
}

function describe(title: TitleState, target: EpisodeTarget): EpisodeToDownload {
  const { season, episode } = target;
  const listed = title.episodesBySeason.get(season)?.find(({ number }) => number === episode);
  const limit = sizeLimit(title, target, settings.values.download_size);
  const max_size = limit && Math.round(limit * SAVED_SOURCE_LEEWAY);
  return { season, episode, name: listed?.name ?? null, max_size };
}

/** the few fields that lists of titles need */
function listItem(details: MediaDetails, mediaType: MediaType): MediaItem {
  const { id, title, name, overview, poster_path, backdrop_path, release_date, first_air_date, vote_average } = details;
  return {
    id, title, name, overview, poster_path, backdrop_path, release_date, first_air_date, vote_average,
    media_type: mediaType,
    genre_ids: details.genres?.map((genre) => genre.id),
  };
}
