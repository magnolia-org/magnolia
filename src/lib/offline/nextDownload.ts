import { get } from "svelte/store";
import { downloads } from "../downloads/downloadStore.svelte";
import { watchProgressStore } from "../stores/watchProgressStore";
import type { WatchProgressEntry, WatchProgressMap } from "../types/backend";
import type { Download } from "../types/downloads";
import type { MediaType } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";

/** the download to play when the user wants to go on with a title. undefined when it has none */
export function nextDownload(
  mediaId: number,
  mediaType: MediaType,
  progress: WatchProgressMap = get(watchProgressStore),
): Download | undefined {
  const episodes = downloads.finished
    .filter((download) => download.media_id === mediaId && download.media_type === mediaType)
    .sort((a, b) => a.season - b.season || a.episode - b.episode);
  return pickNext(episodes, progress[titleKey(mediaId, mediaType)], (id) => Boolean(progress[id]?.watched));
}

/** the first one left to watch from the last watched on, or else before it. `episodes` are in order */
export function pickNext(
  episodes: Download[],
  last: WatchProgressEntry | undefined,
  isWatched: (id: string) => boolean,
): Download | undefined {
  const { currentSeason = 0, currentEpisode = 0 } = last ?? {};
  const isAhead = ({ season, episode }: Download) =>
    season > currentSeason || (season === currentSeason && episode >= currentEpisode);
  const unwatched = episodes.filter(({ id }) => !isWatched(id));
  return unwatched.find(isAhead) ?? unwatched[0] ?? episodes[0];
}
