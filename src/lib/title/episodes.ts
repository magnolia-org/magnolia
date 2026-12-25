import type { EpisodeSlot, WatchProgressEntry } from "../types/backend";
import type { Episode, SeasonDetails } from "../types/tmdb";

export type SeasonMap = Record<number, SeasonDetails>;

/** an episode as it is listed. split anime episodes play from one file, so they are listed as one */
export interface ListedEpisode {
  season: number;
  number: number;
  /** "28", or "28-30" for a split episode */
  numberLabel: string;
  name: string;
  episode: Episode;
}

/** split episodes by "season-episode", each part pointing at the whole group */
export type EpisodeGroups = Map<string, EpisodeSlot[]>;

export function episodeGroups(slots: EpisodeSlot[][] = []): EpisodeGroups {
  const groups: EpisodeGroups = new Map();
  for (const group of slots) {
    for (const [season, episode] of group) groups.set(`${season}-${episode}`, group);
  }
  return groups;
}

export function episodeNumberLabel(season: number, episode: number, groups: EpisodeGroups): string {
  const group = groups.get(`${season}-${episode}`);
  if (!group || group.length < 2) return String(episode);
  return `${group[0]![1]}-${group.at(-1)![1]}`;
}

export function listEpisodes(season: number, seasons: SeasonMap, groups: EpisodeGroups): ListedEpisode[] {
  return (seasons[season]?.episodes ?? [])
    .filter(({ episode_number }) => {
      const first = groups.get(`${season}-${episode_number}`)?.[0];
      return !first || (first[0] === season && first[1] === episode_number);
    })
    .map((episode) => ({
      season,
      number: episode.episode_number,
      numberLabel: episodeNumberLabel(season, episode.episode_number, groups),
      name: groupName(season, episode, seasons, groups),
      episode,
    }));
}

function groupName(season: number, episode: Episode, seasons: SeasonMap, groups: EpisodeGroups): string {
  const names = (groups.get(`${season}-${episode.episode_number}`) ?? [])
    .map(([s, e]) => seasons[s]?.episodes.find((part) => part.episode_number === e)?.name)
    .filter(Boolean);
  return names.join(" / ") || episode.name;
}

export function matchesSearch(listed: ListedEpisode, query: string): boolean {
  const text = query.trim().toLowerCase();
  return !text || listed.name.toLowerCase().includes(text) || String(listed.number).includes(text);
}

/** how much was watched, from 0 to 1 */
export function watchedFraction(progress: WatchProgressEntry | undefined): number {
  if (!progress?.duration || !progress.currentTimestamp) return 0;
  return Math.min(1, progress.currentTimestamp / progress.duration);
}

export function secondsLeft(progress: WatchProgressEntry | undefined): number {
  return Math.max(0, (progress?.duration ?? 0) - (progress?.currentTimestamp ?? 0));
}

export function hasAired(episode: Episode): boolean {
  return !episode.air_date || new Date(episode.air_date) <= new Date();
}
