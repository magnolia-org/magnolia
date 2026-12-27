<script lang="ts">
  import DownloadButton from "../downloads/DownloadButton.svelte";
  import { downloads } from "../downloads/downloadStore.svelte";
  import { connection } from "../offline/connection.svelte";
  import ProgressRing from "../ui/ProgressRing.svelte";
  import EpisodeRow from "./EpisodeRow.svelte";
  import EpisodeRowSkeleton from "./EpisodeRowSkeleton.svelte";
  import { hasAired, matchesSearch, type ListedEpisode } from "./episodes";
  import { mainTarget } from "./playTarget";
  import type { TitleState } from "./titleState.svelte";
  import "../../styles/title/seasons.css";

  interface Props {
    title: TitleState;
    query: string;
    /** undefined until the user picks a season, null once they closed it */
    chosenSeason: number | null | undefined;
    onselect: (listed: ListedEpisode) => void;
    ondownload: (episodes: ListedEpisode[]) => void;
  }

  let { title, query, chosenSeason = $bindable(), onselect, ondownload }: Props = $props();

  const SKELETON_ROWS = 4;

  const seasonNumbers = $derived(connection.offline ? [...title.playableBySeason.keys()] : title.seasonNumbers);
  const openSeason = $derived.by(() => {
    if (chosenSeason !== undefined) return chosenSeason;
    const { season } = mainTarget(title);
    return seasonNumbers.includes(season) ? season : seasonNumbers[0];
  });

  const seasons = $derived(
    seasonNumbers
      .map((number) => {
        const all = title.episodesBySeason.get(number) ?? [];
        const playable = title.playableBySeason.get(number) ?? [];
        return {
          number,
          aired: all.filter(({ episode }) => hasAired(episode)),
          total: all.length,
          watched: all.filter((listed) => title.episodeProgress(number, listed.number)?.watched).length,
          episodes: playable.filter((listed) => matchesSearch(listed, query)),
        };
      })
      .filter((season) => !query || season.episodes.length > 0),
  );

  function downloadOf({ season, number }: ListedEpisode) {
    return downloads.find(title.media.id, "tv", season, number);
  }

  function isNext({ season, number }: ListedEpisode) {
    if (title.watched || (!title.resume && !connection.offline)) return false;
    const next = mainTarget(title);
    return next.season === season && next.episode === number;
  }
</script>

{#each seasons as season (season.number)}
  {const open = $derived(Boolean(query) || openSeason === season.number)}
  <section class={["season", { open }]}>
    <button
      type="button"
      class="season-header"
      aria-expanded={open}
      onclick={() => (chosenSeason = open ? null : season.number)}
    >
      <strong>Season {season.number}</strong>
      {#if season.total > 0}
        <ProgressRing
          value={season.watched / season.total}
          label="{season.watched} of {season.total} episodes watched"
        />
        <span class="season-count" aria-hidden="true">{season.watched}/{season.total}</span>
      {/if}
      <i class="ri-arrow-down-s-line" aria-hidden="true"></i>
    </button>
    {#if season.aired.length > 0 && !connection.offline}
      <div class="season-download">
        <DownloadButton
          items={season.aired.map(downloadOf)}
          noun="season {season.number}"
          onstart={() => ondownload(season.aired)}
        />
      </div>
    {/if}
    {#if open}
      <div class="season-episodes">
        {#each season.episodes as listed (listed.number)}
          <EpisodeRow
            {listed}
            progress={title.episodeProgress(listed.season, listed.number)}
            current={isNext(listed)}
            download={downloadOf(listed)}
            onclick={() => onselect(listed)}
            ondownload={() => ondownload([listed])}
          />
        {:else}
          {#if title.seasonsLoaded}
            <p class="title-notice">This season's episodes couldn't be loaded.</p>
          {:else}
            {#each { length: SKELETON_ROWS }, order}<EpisodeRowSkeleton {order} />{/each}
          {/if}
        {/each}
      </div>
    {/if}
  </section>
{:else}
  {#if query}<p class="title-notice">No episodes match "{query}".</p>{/if}
{/each}
{#if connection.offline && !query && title.unreachableCount > 0}
  <p class={["seasons-rest", { alone: seasons.length === 0 }]}>
    <i class="ri-wifi-off-line" aria-hidden="true"></i>
    {title.unreachableCount}
    {seasons.length > 0 ? "more" : ""}
    {title.unreachableCount === 1 ? "episode needs" : "episodes need"} a connection
  </p>
{/if}
