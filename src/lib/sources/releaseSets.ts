import type { TorrentResult } from "../types/search";
import { formatBytes, plural } from "../utils/format";
import type { SourceHeading } from "./sourceLabels";

/** single releases of one group that together hold several of the wanted episodes */
export interface ReleaseSet {
  /** describes them as though they were one torrent, with the size of an episode */
  pack: TorrentResult;
  /** one for each episode, in order */
  releases: TorrentResult[];
}

// what holding every episode is worth, next to how relevant the releases are
const COVERAGE_WEIGHT = 40;

/** a set for each group and resolution, best first. sets that hold far less than others are left out */
export function releaseSets(results: TorrentResult[], wantedCount: number): ReleaseSet[] {
  if (wantedCount < 2) return [];
  const byGroup = new Map<string, TorrentResult[]>();
  for (const result of results) {
    if (!result.group || !result.wanted_episode) continue;
    const key = `${result.group.toLowerCase()} ${result.resolution ?? ""}`;
    byGroup.set(key, [...(byGroup.get(key) ?? []), result]);
  }
  const sets = [...byGroup].map(([key, found]) => describeSet(key, bestPerEpisode(found), wantedCount));
  const mostEpisodes = Math.max(...sets.map(({ releases }) => releases.length));
  return sets
    .filter(({ releases }) => releases.length > 1 && releases.length >= mostEpisodes / 2)
    .sort((a, b) => b.pack.relevance - a.pack.relevance);
}

export function setHeading({ pack, releases }: ReleaseSet, wantedCount: number): SourceHeading {
  const detail =
    releases.length === wantedCount
      ? `all ${plural(wantedCount, "episode")}`
      : `${releases.length} of ${plural(wantedCount, "episode")}`;
  return { name: pack.group ?? "", detail };
}

function bestPerEpisode(results: TorrentResult[]): TorrentResult[] {
  const best = new Map<string, TorrentResult>();
  for (const result of results) {
    const { season, episode } = result.wanted_episode!;
    const key = `${season}-${episode}`;
    const known = best.get(key);
    if (!known || result.relevance > known.relevance) best.set(key, result);
  }
  return [...best.values()].sort(({ wanted_episode: a }, { wanted_episode: b }) => {
    return a!.season - b!.season || a!.episode - b!.episode;
  });
}

function describeSet(key: string, releases: TorrentResult[], wantedCount: number): ReleaseSet {
  const first = releases[0]!;
  // what differs between the releases would be wrong for some of them
  const shared = <Key extends keyof TorrentResult>(field: Key) =>
    releases.every((release) => release[field] === first[field]) ? first[field] : null;
  const size = average(releases.map(({ size_bytes }) => size_bytes).filter((bytes) => bytes > 0));
  const pack: TorrentResult = {
    ...first,
    title: `${plural(releases.length, "torrent")}, one for each episode`,
    magnet_link: `set:${key}`,
    info_hash: null,
    season: first.wanted_episode!.season,
    episode: first.wanted_episode!.episode,
    scope: "episodes",
    source: shared("source"),
    service: shared("service"),
    video_codec: shared("video_codec"),
    bit_depth: shared("bit_depth"),
    audio_codec: shared("audio_codec"),
    audio_channels: shared("audio_channels"),
    subtitles: shared("subtitles"),
    uploaded: null,
    size: formatBytes(size),
    size_bytes: size,
    // the slowest one decides when all are there
    seeds: Math.min(...releases.map(({ seeds }) => seeds)),
    relevance:
      average(releases.map(({ relevance }) => relevance)) + (COVERAGE_WEIGHT * releases.length) / wantedCount,
  };
  return { pack, releases };
}

function average(numbers: number[]): number {
  return numbers.reduce((sum, number) => sum + number, 0) / Math.max(1, numbers.length);
}
