<script lang="ts">
  import type { MediaType } from "../types/tmdb";
  import Skeleton from "../ui/Skeleton.svelte";
  import EpisodeRowSkeleton from "./EpisodeRowSkeleton.svelte";
  import "../../styles/title/body-skeleton.css";

  let { mediaType }: { mediaType: MediaType } = $props();

  const isMovie = $derived(mediaType === "movie");
  const tabWidths = $derived(isMovie ? ["91px", "51px"] : ["64px", "89px", "51px"]);
</script>

<div role="status" aria-label="Loading">
  <div class="title-bar title-tabs-skeleton">
    {#each tabWidths as width, order (order)}<Skeleton {width} height="16px" {order} />{/each}
  </div>
  {#if isMovie}
    <div class="people-skeleton">
      {#each { length: 10 }, order}
        <div>
          <Skeleton width="148px" height="196px" radius="14px" {order} />
          <Skeleton width="104px" height="14px" {order} />
          <Skeleton width="72px" height="12px" {order} />
        </div>
      {/each}
    </div>
  {:else}
    <div class="season-header"><Skeleton width="104px" height="20px" /></div>
    <div class="season-episodes">
      {#each { length: 4 }, order}<EpisodeRowSkeleton {order} />{/each}
    </div>
  {/if}
</div>
