<script lang="ts">
  import Skeleton from "../ui/Skeleton.svelte";
  import { getRatingColor } from "../utils/colorUtils";
  import { matchesSearch, type ListedEpisode } from "./episodes";
  import type { TitleState } from "./titleState.svelte";
  import "../../styles/title/ratings-grid.css";

  interface Props {
    title: TitleState;
    query: string;
    onselect: (listed: ListedEpisode) => void;
  }

  let { title, query, onselect }: Props = $props();

  // short seasons keep cells from growing huge, long ones wrap and number every cell instead
  const MIN_COLUMNS = 9;
  const MAX_COLUMNS = 12;

  const seasons = $derived(
    [...title.episodesBySeason]
      .map(([number, all]) => ({ number, episodes: all.filter((listed) => matchesSearch(listed, query)) }))
      .filter((season) => season.episodes.length > 0),
  );
  const longest = $derived(Math.max(0, ...seasons.map((season) => season.episodes.length)));
  const columns = $derived(Math.min(MAX_COLUMNS, Math.max(MIN_COLUMNS, longest)));
  const numbered = $derived(longest > MAX_COLUMNS || Boolean(query));
</script>

<div class="ratings-grid" style:--columns={columns} style:--season-gap={numbered ? "14px" : null}>
  {#if !numbered}
    <span></span>
    <div class="ratings-cells" aria-hidden="true">
      {#each { length: longest }, i}<span class="ratings-column">{i + 1}</span>{/each}
    </div>
  {/if}
  {#each seasons as season (season.number)}
    <span class="ratings-season">Season {season.number}</span>
    <div class="ratings-cells">
      {#each season.episodes as listed (listed.number)}
        {const rating = $derived(listed.episode.vote_average || null)}
        <button
          type="button"
          class={["ratings-cell", { unrated: !rating }]}
          style:--rating-color={rating ? getRatingColor(rating) : null}
          title={listed.name}
          aria-label="Season {season.number} episode {listed.numberLabel}, {rating
            ? `rated ${rating.toFixed(1)}`
            : 'not rated'}"
          onclick={() => onselect(listed)}
        >
          {#if numbered}<small>{listed.numberLabel}</small>{/if}
          {rating?.toFixed(1) ?? "-"}
        </button>
      {/each}
    </div>
  {/each}
</div>
{#if seasons.length === 0}
  {#if title.seasonsLoaded}
    <p class="title-notice">{query ? `No episodes match "${query}".` : "There are no ratings to show."}</p>
  {:else}
    <div class="ratings-skeleton">
      {#each { length: MIN_COLUMNS * 2 }, order}<Skeleton height="60px" radius="12px" {order} />{/each}
    </div>
  {/if}
{/if}
