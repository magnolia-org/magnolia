<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { SourcePicker } from "../title/sourcePicker.svelte";
  import type { TitleState } from "../title/titleState.svelte";
  import Button from "../ui/Button.svelte";
  import FilterChip from "../ui/FilterChip.svelte";
  import Notice from "../ui/Notice.svelte";
  import SegmentedControl from "../ui/SegmentedControl.svelte";
  import Select from "../ui/Select.svelte";
  import Skeleton from "../ui/Skeleton.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import { plural, releaseYear } from "../utils/format";
  import { episodeCode, mediaTitle } from "../utils/media";
  import OwnTorrent from "./OwnTorrent.svelte";
  import QueryField from "./QueryField.svelte";
  import {
    filterAndSort,
    hasEnglishSubtitles,
    hasHdr,
    resolutionCounts,
    SORT_OPTIONS,
    type SortId,
    type SourceFilters,
  } from "./sourceList";
  import SourceResults from "./SourceResults.svelte";
  import { TrackerChoice } from "./trackerChoice.svelte";
  import TrackerMenu from "./TrackerMenu.svelte";
  import "../../styles/sources/source-dialog.css";

  interface Props {
    title: TitleState;
    picker: SourcePicker;
    search: NonNullable<SourcePicker["search"]>;
    target: NonNullable<SourcePicker["target"]>;
  }

  let { title, picker, search, target }: Props = $props();

  // several trackers picked in a row become one search
  const TRACKER_CHANGE_MS = 400;
  // so the bar shows up before the first tracker answers
  const MIN_PROGRESS = 0.06;
  const SKELETON_ROWS = 3;
  const NO_FILTERS: SourceFilters = {
    resolution: "all",
    hdrOnly: false,
    subtitledOnly: false,
    showLowQuality: false,
  };

  const trackers = new TrackerChoice();
  let filters = $state({ ...NO_FILTERS });
  let sort = $state<SortId>("best");
  let trackerTimer: ReturnType<typeof setTimeout> | undefined;

  const isMovie = $derived(title.mediaType === "movie");
  const name = $derived(mediaTitle(title.details ?? title.media));
  const subtitle = $derived.by(() => {
    if (isMovie) return [name, releaseYear(title.details ?? title.media)].filter(Boolean).join(", ");
    const listed = title.episodesBySeason.get(target.season)?.find(({ number }) => number === target.episode);
    const place = `${name}, ${episodeCode(target.season, listed?.numberLabel ?? target.episode)}`;
    return listed ? `${place} ${listed.name}` : place;
  });
  const animeNote = $derived(search.anime ? `Released as ${search.anime.title}, episode ${search.anime.episode}` : "");

  const downloadNote = $derived(
    picker.toDownload.length > 1 ? `${picker.toDownload.length} episodes need one, so a pack is the quickest` : "",
  );

  const progress = $derived.by(() => {
    if (!search.running) return null;
    const finished = search.jobs.filter(({ status }) => status !== "running").length;
    return Math.max(MIN_PROGRESS, search.jobs.length > 0 ? finished / search.jobs.length : 0);
  });
  const stillSearching = $derived([
    ...new Set(search.jobs.filter(({ status }) => status === "running").map(({ tracker }) => tracker)),
  ]);

  // the filters count what they would show, without the low quality rips that stay hidden
  const countable = $derived(search.results.filter((result) => filters.showLowQuality || !result.low_quality));
  const lowQualityCount = $derived(search.results.filter((result) => result.low_quality).length);
  const hdrCount = $derived(countable.filter(hasHdr).length);
  const subtitledCount = $derived(countable.filter(hasEnglishSubtitles).length);
  const shown = $derived(filterAndSort(search.results, filters, sort));

  const seasonQuery = $derived(`${name} S${String(target.season).padStart(2, "0")}`);
  const widerQuery = $derived(isMovie ? name : seasonQuery);

  onMount(() => {
    trackers.load();
  });
  onDestroy(() => clearTimeout(trackerTimer));

  function searchAgain(query: string | null) {
    picker.searchAgain(trackers.chosen, query);
  }

  /** the words typed by hand, null while the search goes by the title */
  function customQuery(): string | null {
    return search.query === search.originalQuery ? null : search.query;
  }

  function searchChangedTrackers() {
    clearTimeout(trackerTimer);
    trackerTimer = setTimeout(() => searchAgain(customQuery()), TRACKER_CHANGE_MS);
  }

  function searchAllTrackers() {
    trackers.chooseAll();
    searchAgain(customQuery());
  }
</script>

{#snippet ownTorrent()}<OwnTorrent onselect={(torrent) => picker.selectTorrent(torrent)} />{/snippet}

{#snippet tools()}
  <div class="source-tools" inert={picker.selecting !== null}>
    <QueryField query={search.query} originalQuery={search.originalQuery} {progress} onsearch={searchAgain} />
    <TrackerMenu choice={trackers} jobs={search.jobs} searching={search.running} onchange={searchChangedTrackers} />
  </div>
  {#if search.results.length > 0}
    <div class="source-tools filters" inert={picker.selecting !== null}>
      <SegmentedControl
        label="Resolution"
        options={[
          { id: "all", label: "All", count: countable.length },
          ...resolutionCounts(countable).map(({ id, count }) => ({ id, label: id, count })),
        ]}
        bind:value={filters.resolution}
      />
      {#if hdrCount > 0}
        <FilterChip label="HDR" icon="ri-contrast-2-line" count={hdrCount} bind:active={filters.hdrOnly} />
      {/if}
      {#if subtitledCount > 0}
        <FilterChip
          label="English subtitles"
          icon="ri-closed-captioning-line"
          count={subtitledCount}
          bind:active={filters.subtitledOnly}
        />
      {/if}
      <span class="source-tools-gap"></span>
      <Select label="Sort" showLabel options={SORT_OPTIONS} bind:value={sort} />
    </div>
  {/if}
{/snippet}

{#snippet loadingFiles()}
  <p class="source-picked">
    <i class="ri-loader-4-line" aria-hidden="true"></i>
    <span>Getting the file list of {picker.selecting?.title}</span>
  </p>
  <Button onclick={() => picker.cancelSelection()}>Cancel</Button>
{/snippet}

<TitledDialog
  title={picker.toDownload.length > 0 ? "Choose a source to download" : "Choose a source"}
  subtitle={[subtitle, animeNote, downloadNote].filter(Boolean).join(". ")}
  width="1120px"
  tall
  onclose={() => picker.closeSearch()}
  actions={ownTorrent}
  {tools}
  footer={picker.selecting ? loadingFiles : undefined}
>
  <div class={["source-content", { waiting: picker.selecting }]} inert={picker.selecting !== null}>
    {#if search.running}
      <p class="source-section-heading" role="status">
        {stillSearching.length > 0 ? `Still searching ${stillSearching.join(", ")}` : "Searching"}
      </p>
    {/if}
    {#if search.results.length === 0 && search.running}
      {#each { length: SKELETON_ROWS }, order}
        <div class="source-skeleton">
          <Skeleton width="92px" height="76px" radius="12px" {order} />
          {#if !isMovie}<Skeleton width="136px" height="76px" radius="12px" {order} />{/if}
          <Skeleton width="{40 + order * 8}%" height="44px" radius="12px" {order} />
        </div>
      {/each}
    {:else if search.results.length === 0}
      <Notice
        icon="ri-file-search-line"
        title="No torrents for this {isMovie ? 'movie' : 'episode'}"
        text={isMovie
          ? `Nothing came up for "${search.query}". Other words or more trackers may still find it.`
          : `Nothing came up for "${search.query}". A pack for the whole season may still have it.`}
      >
        {#if search.query !== widerQuery}
          <Button kind="main" icon="ri-search-line" onclick={() => searchAgain(widerQuery)}>Search "{widerQuery}"</Button>
        {/if}
        {#if trackers.chosen.length < trackers.installed.length}
          <Button onclick={searchAllTrackers}>Search all trackers</Button>
        {/if}
      </Notice>
    {:else if shown.length === 0}
      <Notice icon="ri-filter-off-line" title="Nothing matches these filters">
        <Button onclick={() => (filters = { ...NO_FILTERS, showLowQuality: countable.length === 0 })}>Show everything</Button>
      </Notice>
    {:else}
      <SourceResults
        {title}
        {target}
        results={shown}
        showBest={sort === "best" && !search.running}
        lastUsedTorrent={picker.lastUsedTorrent}
        downloadCount={picker.toDownload.length}
        onselect={(result) => picker.selectTorrent(result)}
      />
    {/if}
    {#if lowQualityCount > 0 && shown.length > 0}
      <div class="source-section-heading">
        {plural(lowQualityCount, "cam rip")} {filters.showLowQuality ? "shown" : "hidden"}
        <Button size="small" kind="bare" onclick={() => (filters.showLowQuality = !filters.showLowQuality)}>
          {filters.showLowQuality ? "Hide" : "Show"}
        </Button>
      </div>
    {/if}
  </div>
</TitledDialog>
