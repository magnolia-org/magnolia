import { startDownloads } from "../api/backend";
import type { EpisodeTarget } from "../title/playTarget";
import type { TitleState } from "../title/titleState.svelte";
import type { EpisodeToDownload } from "../types/downloads";
import type { MediaDetails, MediaItem, MediaType, SeasonDetails } from "../types/tmdb";

/** downloads what has a source already, and returns the episodes that need one picked first */
export async function requestDownload(title: TitleState, targets: EpisodeTarget[]): Promise<EpisodeTarget[]> {
  const { details, mediaType } = title;
  if (!details) return [];
  const seasons = Object.fromEntries(
    [...new Set(targets.map(({ season }) => season))]
      .filter((season) => title.seasons[season])
      .map((season) => [season, forOfflineUse(title.seasons[season]!)]),
  );
  return startDownloads({
    media: listItem(details, mediaType),
    mediaId: title.media.id,
    mediaType,
    episodes: targets.map((target) => describe(title, target)),
    details: withoutExtras(details),
    seasons,
    artwork: artworkOf(details, targets, seasons),
  });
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
  };
}

/** other titles can't be opened offline, so there is no point in keeping them */
function withoutExtras(details: MediaDetails): MediaDetails {
  const { recommendations, similar, images, videos, ...rest } = details as MediaDetails & Record<string, unknown>;
  return rest as unknown as MediaDetails;
}

function forOfflineUse({ episodes }: SeasonDetails): SeasonDetails {
  return {
    episodes: episodes.map((episode) => {
      const { guest_stars, ...rest } = episode as typeof episode & { guest_stars?: unknown };
      return rest;
    }),
  };
}

function artworkOf(details: MediaDetails, targets: EpisodeTarget[], seasons: Record<number, SeasonDetails>) {
  const stills = targets.map(({ season, episode }) => ({
    size: "w300",
    path: seasons[season]?.episodes.find(({ episode_number }) => episode_number === episode)?.still_path,
  }));
  return [{ size: "w500", path: details.poster_path }, { size: "w1280", path: details.backdrop_path }, ...stills].filter(
    (image): image is { size: string; path: string } => Boolean(image.path),
  );
}
