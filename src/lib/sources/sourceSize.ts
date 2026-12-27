import { hasAired } from "../title/episodes";
import type { EpisodeTarget } from "../title/playTarget";
import type { TitleState } from "../title/titleState.svelte";
import type { TorrentResult } from "../types/search";

/** bytes for each episode in a torrent, or for the movie. null when the tracker doesn't say */
export function sizePerEpisode(result: TorrentResult, title: TitleState, target: EpisodeTarget): number | null {
  if (!result.size_bytes) return null;
  return result.size_bytes / Math.max(1, episodeCount(result, title, target));
}

/** torrents that hold something else have no size worth comparing, so they are never too large */
export function isTooLarge(size: number | null, limit: number | null, result: TorrentResult): boolean {
  return size !== null && limit !== null && size > limit && result.match_kind !== "mismatch";
}

function episodeCount(result: TorrentResult, title: TitleState, target: EpisodeTarget): number {
  const { scope, episode, episode_end: episodeEnd } = result;
  const season = result.season ?? target.season;
  switch (scope) {
    case "season":
      return airedEpisodes(title, season, season);
    case "seasons":
      return airedEpisodes(title, season, result.season_end ?? season);
    case "complete":
      return airedEpisodes(title, 1, title.seasonNumbers.at(-1) ?? 1);
    case "episodes":
      return (episodeEnd ?? 0) - (episode ?? 0) + 1;
    default:
      return 1;
  }
}

function airedEpisodes(title: TitleState, first: number, last: number): number {
  return title.seasonNumbers
    .filter((season) => season >= first && season <= last)
    .flatMap((season) => title.episodesBySeason.get(season) ?? [])
    .filter(({ episode }) => hasAired(episode)).length;
}
