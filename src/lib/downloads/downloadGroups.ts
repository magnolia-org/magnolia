import type { Download } from "../types/downloads";
import type { MediaItem, MediaType } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";

/** all downloads of one movie or show, in episode order */
export interface DownloadGroup {
  key: string;
  media: MediaItem;
  mediaType: MediaType;
  finished: Download[];
  unfinished: Download[];
  /** bytes of the finished ones */
  size: number;
}

/** titles that still download come first, then the largest */
export function groupByTitle(downloads: Download[]): DownloadGroup[] {
  const groups = new Map<string, Download[]>();
  for (const download of downloads) {
    const key = titleKey(download.media_id, download.media_type);
    groups.set(key, [...(groups.get(key) ?? []), download]);
  }
  return [...groups]
    .map(([key, items]) => createGroup(key, items))
    .sort(
      (a, b) => Number(b.unfinished.length > 0) - Number(a.unfinished.length > 0) || b.size - a.size,
    );
}

function createGroup(key: string, items: Download[]): DownloadGroup {
  const { media, media_id, media_type } = items[0]!;
  const inOrder = [...items].sort((a, b) => a.season - b.season || a.episode - b.episode);
  const finished = inOrder.filter(({ state }) => state === "done");
  return {
    key,
    media: { ...media, id: media_id, media_type },
    mediaType: media_type,
    finished,
    unfinished: inOrder.filter(({ state }) => state !== "done"),
    size: finished.reduce((sum, { size }) => sum + size, 0),
  };
}

const COLORS = ["#e2dfe4", "#8fb0f0", "#b59af0", "#5fcf9e"];
const OTHER_COLOR = "#5a575c";

/** tells the largest titles apart in the storage bar, by group key */
export function storageColors(groups: DownloadGroup[]): Map<string, string> {
  const bySize = [...groups].sort((a, b) => b.size - a.size);
  return new Map(bySize.map(({ key }, index) => [key, COLORS[index] ?? OTHER_COLOR]));
}
