import { getAllSelections, parseReleaseTitle } from "../api/backend";
import type { Resolution } from "../types/search";
import { magnetName } from "../utils/magnet";

export interface SavedTorrent {
  magnetLink: string;
  name: string;
  resolution: Resolution | null;
  /** the episodes that play from it, by season. a movie is season 0, episode 0 */
  episodes: Map<number, number[]>;
}

export async function loadSavedTorrents(showId: number): Promise<SavedTorrent[]> {
  const selections = await getAllSelections(showId);
  const torrents = new Map<string, SavedTorrent>();
  for (const [season, { episodes }] of Object.entries(selections?.seasons ?? {})) {
    for (const [episode, { magnet_link: magnetLink }] of Object.entries(episodes)) {
      const torrent = torrents.get(magnetLink) ?? {
        magnetLink,
        name: magnetName(magnetLink) || "Unnamed torrent",
        resolution: null,
        episodes: new Map<number, number[]>(),
      };
      torrents.set(magnetLink, torrent);
      const numbers = [...(torrent.episodes.get(Number(season)) ?? []), Number(episode)];
      torrent.episodes.set(Number(season), numbers.sort((a, b) => a - b));
    }
  }
  return Promise.all(
    [...torrents.values()].map(async (torrent) => {
      const release = await parseReleaseTitle(torrent.name).catch(() => null);
      return { ...torrent, resolution: release?.resolution ?? null };
    }),
  );
}

/** [1, 2, 3, 5] -> "Plays episodes 1 to 3 and 5" */
export function describeEpisodes(numbers: number[]): string {
  const ranges: [number, number][] = [];
  for (const number of numbers) {
    const last = ranges.at(-1);
    if (last && number === last[1] + 1) last[1] = number;
    else ranges.push([number, number]);
  }
  const parts = ranges.map(([from, to]) => (from === to ? String(from) : `${from} to ${to}`));
  const text = new Intl.ListFormat("en").format(parts);
  return `Plays ${numbers.length === 1 ? "episode" : "episodes"} ${text}`;
}
