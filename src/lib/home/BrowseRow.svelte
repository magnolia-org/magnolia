<script lang="ts">
  import { onMount } from "svelte";
  import { fetchBrowseList } from "../api/browseLists";
  import { emitAppEvent } from "../app/events";
  import { connection } from "../offline/connection.svelte";
  import type { MediaItem } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import MediaTile from "../ui/MediaTile.svelte";
  import Skeleton from "../ui/Skeleton.svelte";
  import { titleKey } from "../utils/episodeKeys";
  import { mediaTypeOf } from "../utils/media";
  import MediaRow from "./MediaRow.svelte";

  let { category, title }: { category: string; title: string } = $props();

  const SKELETON_TILES = 10;

  /** null while loading */
  let items = $state.raw<MediaItem[] | null>(null);
  let failed = $state(false);

  async function load() {
    failed = connection.offline;
    if (failed) return;
    try {
      items = (await fetchBrowseList({ category })).results;
    } catch (error) {
      console.error(`failed to load the ${category} list:`, error);
      failed = true;
    }
  }

  onMount(() => {
    load();
    return connection.onReturn(() => failed && load());
  });
</script>

{#if items === null || items.length > 0}
  <MediaRow {title} onviewall={items ? () => emitAppEvent("viewAll", { title, category }) : undefined}>
    {#if items}
      {#each items as item (titleKey(item.id, mediaTypeOf(item)))}<MediaTile {item} />{/each}
    {:else if failed}
      <div class="media-row-failed">
        <span>Couldn't load this list</span>
        <Button size="small" icon="ri-refresh-line" onclick={load}>Try again</Button>
      </div>
    {:else}
      {#each { length: SKELETON_TILES }, order}<Skeleton width="164px" height="246px" radius="14px" {order} />{/each}
    {/if}
  </MediaRow>
{/if}
