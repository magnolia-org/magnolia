import type { HistoryItem } from "../types/backend";
import type { MediaItem, MediaType } from "../types/tmdb";

export function mediaTitle(media: MediaItem): string {
  return media.title || media.name || "";
}

/** lists of one kind leave the type out, but only movies have a title and only shows a name */
export function mediaTypeOf(media: MediaItem): MediaType {
  return media.media_type ?? (media.name && !media.title ? "tv" : "movie");
}

export function episodeCode(season: number, episode: number | string): string {
  return `S${season} E${episode}`;
}

/** history items carry the last position, which must not follow the title into other places */
export function withoutPosition(item: MediaItem): MediaItem {
  const {
    finished, watchedAt, watched_at, currentSeason, currentEpisode, currentTimestamp,
    current_season, current_episode, current_timestamp, ...media
  } = item as HistoryItem;
  return media;
}
