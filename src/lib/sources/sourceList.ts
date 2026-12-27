import type { Resolution, TorrentResult } from "../types/search";
import type { ReleaseSet } from "./releaseSets";

export type SortId = "best" | "seeds" | "newest" | "largest" | "smallest";
export type ResolutionFilter = Resolution | "all";

export interface SourceFilters {
  resolution: ResolutionFilter;
  hdrOnly: boolean;
  subtitledOnly: boolean;
  showLowQuality: boolean;
}

export interface SourceSection {
  id: "exact" | "pack" | "set" | "unknown" | "larger" | "mismatch";
  title: string;
  items: TorrentResult[];
}

export const SORT_OPTIONS: { id: SortId; label: string; icon: string }[] = [
  { id: "best", label: "Best match", icon: "ri-sparkling-line" },
  { id: "seeds", label: "Most seeders", icon: "ri-arrow-up-circle-line" },
  { id: "newest", label: "Newest", icon: "ri-time-line" },
  { id: "largest", label: "Largest", icon: "ri-hard-drive-3-line" },
  { id: "smallest", label: "Smallest", icon: "ri-file-reduce-line" },
];

const RESOLUTIONS: Resolution[] = ["8K", "4K", "1440p", "1080p", "720p", "SD"];

const HEALTHY_SEEDS = 10;

const SORTERS: Record<SortId, (a: TorrentResult, b: TorrentResult) => number> = {
  best: (a, b) => b.relevance - a.relevance,
  seeds: (a, b) => b.seeds - a.seeds || b.relevance - a.relevance,
  newest: (a, b) => (b.uploaded ?? 0) - (a.uploaded ?? 0),
  largest: (a, b) => b.size_bytes - a.size_bytes,
  // an unknown size is not a small one
  smallest: (a, b) => (a.size_bytes || Infinity) - (b.size_bytes || Infinity),
};

export function hasHdr(result: TorrentResult): boolean {
  return (result.hdr?.length ?? 0) > 0;
}

export function hasEnglishSubtitles({ subtitles }: TorrentResult): boolean {
  return subtitles === "english" || subtitles === "multi" || subtitles === "hardcoded";
}

export function isPack({ scope }: TorrentResult): boolean {
  return scope === "season" || scope === "seasons" || scope === "complete" || scope === "episodes";
}

export function resolutionCounts(results: TorrentResult[]): { id: Resolution; count: number }[] {
  return RESOLUTIONS.map((id) => ({ id, count: results.filter(({ resolution }) => resolution === id).length })).filter(
    ({ count }) => count > 0,
  );
}

export function filterAndSort(results: TorrentResult[], filters: SourceFilters, sort: SortId): TorrentResult[] {
  return results
    .filter(
      (result) =>
        (filters.showLowQuality || !result.low_quality) &&
        (filters.resolution === "all" || result.resolution === filters.resolution) &&
        (!filters.hdrOnly || hasHdr(result)) &&
        (!filters.subtitledOnly || hasEnglishSubtitles(result)),
    )
    .sort(SORTERS[sort]);
}

/**
 * groups sorted results by how well they fit, best group first. packs go first when several episodes are wanted.
 * `larger` are those over the size limit, `sets` hold several episodes in single releases
 */
export function groupByMatch(
  results: TorrentResult[],
  larger: TorrentResult[],
  sets: ReleaseSet[],
  isMovie: boolean,
  wantsSeveral: boolean,
): SourceSection[] {
  const section = (id: SourceSection["id"], title: string): SourceSection => ({
    id,
    title,
    items: results.filter((result) => (result.match_kind ?? "unknown") === id),
  });
  const packs = section("pack", "Packs with this episode");
  const singles = section("exact", isMovie ? "Movie" : "Single episodes");
  // the backend ranks packs against single copies, so the group with its favorite comes first
  const packsFirst = wantsSeveral || topRelevance(packs) >= topRelevance(singles);
  const groupSets = { id: "set" as const, title: "Each episode from the same group", items: sets.map(({ pack }) => pack) };
  return [
    packsFirst ? packs : singles,
    groupSets,
    packsFirst ? singles : packs,
    section("unknown", "Other results"),
    { id: "larger" as const, title: "Larger ones", items: larger },
    section("mismatch", isMovie ? "Probably not this movie" : "Other episodes and seasons"),
  ].filter(({ items }) => items.length > 0);
}

/**
 * the one to recommend, if anything fits. when several episodes are wanted a pack or a set saves picking each
 * of them, so it wins over better single episodes, but only a solid one
 */
export function bestMatch(sections: SourceSection[], wantsSeveral: boolean): TorrentResult | undefined {
  const itemsOf = (id: SourceSection["id"]) => sections.find((section) => section.id === id)?.items ?? [];
  const packs = itemsOf("pack");
  const solidPack = wantsSeveral ? mostRelevant(packs.filter(isSolid)) : undefined;
  return solidPack ?? itemsOf("set").find(isSolid) ?? mostRelevant([...packs, ...itemsOf("exact")]) ?? mostRelevant(itemsOf("unknown"));
}

/** enough seeders to arrive in good time, and a known picture quality */
function isSolid({ seeds, resolution }: TorrentResult): boolean {
  return seeds >= HEALTHY_SEEDS && Boolean(resolution);
}

function mostRelevant(results: TorrentResult[]): TorrentResult | undefined {
  return [...results].sort(SORTERS.best)[0];
}

function topRelevance({ items }: SourceSection): number {
  return items.reduce((top, { relevance }) => Math.max(top, relevance), -Infinity);
}
