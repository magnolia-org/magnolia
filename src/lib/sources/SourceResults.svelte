<script lang="ts">
  import { resultKey } from "../api/torrentSearch";
  import type { EpisodeTarget } from "../title/playTarget";
  import type { TitleState } from "../title/titleState.svelte";
  import type { TorrentResult } from "../types/search";
  import Button from "../ui/Button.svelte";
  import { setHeading, type ReleaseSet } from "./releaseSets";
  import { bestMatch, groupByMatch, isPack, type SourceSection } from "./sourceList";
  import { sourceHeading } from "./sourceLabels";
  import SourceRow from "./SourceRow.svelte";
  import { sizePerEpisode } from "./sourceSize";

  interface Props {
    title: TitleState;
    target: EpisodeTarget;
    results: TorrentResult[];
    /** those over the size limit */
    larger: TorrentResult[];
    /** what is made up of single releases by one group */
    sets: ReleaseSet[];
    /** puts the best result on show, which only makes sense while they are sorted by match */
    showBest: boolean;
    lastUsedTorrent: string;
    /** how many episodes the pick is to download, 0 when it is to play one */
    downloadCount: number;
    onselect: (result: TorrentResult) => void;
    onselectset: (set: ReleaseSet) => void;
  }

  let { title, target, results, larger, sets, showBest, lastUsedTorrent, downloadCount, onselect, onselectset }: Props = $props();

  const FIRST_ROWS = 25;
  const MORE_ROWS = 50;
  const PACK_PICTURES = 3;

  let showMismatches = $state(false);
  let rowLimits = $state<Partial<Record<SourceSection["id"], number>>>({});

  const isMovie = $derived(title.mediaType === "movie");
  const backdrop = $derived((title.details ?? title.media).backdrop_path);
  const sections = $derived(groupByMatch(results, larger, sets, isMovie, downloadCount > 1));
  const best = $derived(showBest ? bestMatch(sections, downloadCount > 1) : undefined);

  /** only what is wanted gets downloaded from a pack, so its whole size says little */
  function episodeSize(result: TorrentResult): number | null {
    return downloadCount > 0 && !isMovie && isPack(result) ? sizePerEpisode(result, title, target) : null;
  }

  function pictures(result: TorrentResult): string[] {
    if (isMovie || !isPack(result)) return [];
    const episodes = title.episodesBySeason.get(result.season ?? target.season) ?? [];
    const first = result.scope === "episodes" ? Math.max(0, episodes.findIndex(({ number }) => number === result.episode)) : 0;
    return episodes
      .slice(first)
      .flatMap(({ episode }) => episode.still_path ?? [])
      .slice(0, PACK_PICTURES)
      .reverse();
  }
</script>

{#snippet row(result: TorrentResult)}
  {const isBest = $derived(result === best)}
  {const set = $derived(sets.find(({ pack }) => pack === result))}
  <SourceRow
    {result}
    {isMovie}
    heading={set ? setHeading(set, downloadCount) : sourceHeading(result, title, target)}
    best={isBest}
    lastUsed={result.title === lastUsedTorrent}
    downloading={downloadCount > 0}
    episodeSize={set ? result.size_bytes : episodeSize(result)}
    art={isBest ? (backdrop ? [backdrop] : []) : pictures(result)}
    onselect={() => (set ? onselectset(set) : onselect(result))}
  />
{/snippet}

<div class="source-results">
  {#if best}{@render row(best)}{/if}
  {#each sections as { id, title: heading, items }, position (id)}
    {const rows = $derived(items.filter((result) => result !== best))}
    {const limit = $derived(rowLimits[id] ?? FIRST_ROWS)}
    {const folded = $derived(id === "mismatch" && !showMismatches)}
    {#if rows.length > 0}
      <!-- right below the best match, more of the same kind needs no introduction -->
      {#if id === "mismatch"}
        <div class="source-section-heading">
          {heading}
          <Button size="small" kind="bare" aria-expanded={showMismatches} onclick={() => (showMismatches = !showMismatches)}>
            {folded ? `Show ${rows.length}` : "Hide"}
          </Button>
        </div>
      {:else if (position > 0 || !best || !items.includes(best)) && !(isMovie && id === "exact")}
        <div class="source-section-heading">{heading}</div>
      {/if}
      {#if !folded}
        {#each rows.slice(0, limit) as result (resultKey(result))}{@render row(result)}{/each}
        {#if rows.length > limit}
          <Button kind="bare" onclick={() => (rowLimits[id] = limit + MORE_ROWS)}>
            Show {Math.min(rows.length - limit, MORE_ROWS)} more
          </Button>
        {/if}
      {/if}
    {/if}
  {/each}
</div>
