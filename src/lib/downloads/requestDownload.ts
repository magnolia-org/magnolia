import { startDownloads } from "../api/backend";
import { saveMissingTitles } from "../offline/saveTitles";
import type { EpisodeTarget } from "../title/playTarget";
import type { TitleState } from "../title/titleState.svelte";
import type { EpisodeToDownload } from "../types/downloads";
import type { MediaDetails, MediaItem, MediaType } from "../types/tmdb";

/** downloads what has a source already, and returns the episodes that need one picked first */
export async function requestDownload(title: TitleState, targets: EpisodeTarget[]): Promise<EpisodeTarget[]> {
  const { details, mediaType } = title;
  if (!details) return [];
  const missing = await startDownloads({
    media: listItem(details, mediaType),
    mediaId: title.media.id,
    mediaType,
    episodes: targets.map((target) => describe(title, target)),
  });
  saveMissingTitles();
  return missing;
}

function describe(title: TitleState, { season, episode }: EpisodeTarget): EpisodeToDownload {
  const listed = title.episodesBySeason.get(season)?.find(({ number }) => number === episode);
  return { season, episode, name: listed?.name ?? null };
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
