<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import { emitAppEvent } from "../app/events";
  import type { MediaItem } from "../types/tmdb";
  import { fadeInImage } from "../utils/fadeInImage";
  import { releaseYear } from "../utils/format";
  import { mediaTitle } from "../utils/media";
  import Score from "./Score.svelte";
  import TileActions from "./TileActions.svelte";
  import "../../styles/ui/media-tile.css";

  /** a poster. `fluid` fills the width it is given, for grids */
  let { item, fluid = false }: { item: MediaItem; fluid?: boolean } = $props();

  const title = $derived(mediaTitle(item));
</script>

<div class={["media-tile", { fluid }]}>
  <button type="button" class="media-tile-open" aria-label={title} onclick={() => emitAppEvent("openMediaDetail", item)}>
    {#if item.poster_path}
      <img src={getImageUrl(item.poster_path, "w342")} alt="" loading="lazy" decoding="async" {@attach fadeInImage} />
    {:else}
      <span class="media-tile-no-art"><i class="ri-film-line" aria-hidden="true"></i></span>
    {/if}
    <span class="media-tile-text">
      <strong>{title}</strong>
      {releaseYear(item) ?? ""}<Score value={item.vote_average} />
    </span>
  </button>
  <TileActions {item} />
</div>
