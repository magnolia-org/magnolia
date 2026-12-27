import type { EpisodeTarget } from "../title/playTarget";
import type { TitleState } from "../title/titleState.svelte";
import type { Settings } from "../types/backend";
import type { SelectOption } from "../ui/Select.svelte";

export type DownloadSize = Settings["download_size"];

export const SIZE_OPTIONS: SelectOption<DownloadSize>[] = [
  { id: "any", label: "Any size" },
  { id: "medium", label: "Medium", hint: "2 GB an hour" },
  { id: "small", label: "Small", hint: "1 GB an hour" },
];

const GB = 1024 ** 3;
const BYTES_PER_MINUTE: Record<DownloadSize, number> = {
  any: Infinity,
  medium: (2 * GB) / 60,
  small: GB / 60,
};

/** the most bytes the file of a movie or episode may have, null for any size */
export function sizeLimit(title: TitleState, target: EpisodeTarget, size: DownloadSize): number | null {
  const minutes = runtime(title, target);
  // without a runtime there is nothing to measure by
  return size === "any" || !minutes ? null : minutes * BYTES_PER_MINUTE[size];
}

/** what an episode may take on average */
export function averageLimit(title: TitleState, targets: EpisodeTarget[], size: DownloadSize): number | null {
  return average(targets.map((target) => sizeLimit(title, target, size) ?? 0));
}

/** in minutes. an episode without one is as long as the others */
function runtime(title: TitleState, { season, episode }: EpisodeTarget): number | null {
  if (title.mediaType === "movie") return title.details?.runtime || null;
  // the parts of a split episode share a file
  const parts = title.groups.get(`${season}-${episode}`) ?? [[season, episode] as const];
  const runtimes = parts.map(([s, e]) => seasonRuntimes(title, s).get(e) ?? 0);
  if (runtimes.every((minutes) => minutes > 0)) return runtimes.reduce((sum, minutes) => sum + minutes, 0);
  const usual = average(title.seasonNumbers.flatMap((number) => [...seasonRuntimes(title, number).values()]));
  return usual && usual * parts.length;
}

function seasonRuntimes(title: TitleState, season: number): Map<number, number> {
  const episodes = title.seasons[season]?.episodes ?? [];
  return new Map(episodes.map(({ episode_number, runtime }) => [episode_number, runtime ?? 0]));
}

/** of those that are known, so not 0 */
function average(numbers: number[]): number | null {
  const known = numbers.filter((number) => number > 0);
  return known.length > 0 ? known.reduce((sum, number) => sum + number, 0) / known.length : null;
}
