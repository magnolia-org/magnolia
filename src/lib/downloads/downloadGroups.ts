import type { Download } from "../types/downloads";
import type { MediaItem, MediaType } from "../types/tmdb";
import { titleKey } from "../utils/episodeKeys";
import { isUnfinished } from "./downloadStore.svelte";

/** all downloads of one movie or show, in episode order */
export interface DownloadGroup {
  key: string;
  media: MediaItem;
  mediaType: MediaType;
  /** what is there or on its way */
  all: Download[];
  finished: Download[];
  unfinished: Download[];
  /** next episodes that can't be downloaded until the user picks a source */
  unsourced: Download[];
  /** bytes of the finished ones */
  size: number;
  /** bytes that are there, also of unfinished ones */
  downloaded: number;
  /** bytes of all of them, null until every size is known */
  totalSize: number | null;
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
  const all = inOrder.filter(({ state }) => state !== "unsourced");
  const finished = inOrder.filter(({ state }) => state === "done");
  return {
    key,
    media: { ...media, id: media_id, media_type },
    mediaType: media_type,
    all,
    finished,
    unfinished: all.filter(isUnfinished),
    unsourced: inOrder.filter(({ state }) => state === "unsourced"),
    size: sumSizes(finished),
    downloaded: all.reduce((sum, { downloaded }) => sum + downloaded, 0),
    totalSize: all.every(({ size }) => size > 0) ? sumSizes(all) : null,
  };
}

export function sumSizes(items: Download[]): number {
  return items.reduce((sum, { size }) => sum + size, 0);
}

const COLORS = ["#e2dfe4", "#8fb0f0", "#b59af0", "#5fcf9e"];
const OTHER_COLOR = "#5a575c";

/** tells the largest titles apart in the storage bar, by group key */
export function storageColors(groups: DownloadGroup[]): Map<string, string> {
  const bySize = [...groups].sort((a, b) => b.size - a.size);
  return new Map(bySize.map(({ key }, index) => [key, COLORS[index] ?? OTHER_COLOR]));
}
