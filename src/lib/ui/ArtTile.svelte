<script lang="ts">
  import type { Snippet } from "svelte";
  import { getTitleLogo, logoWidth } from "../api/titleLogos";
  import { getImageUrl } from "../api/tmdb";
  import { emitAppEvent } from "../app/events";
  import { connection } from "../offline/connection.svelte";
  import type { ChosenLogo, MediaItem } from "../types/tmdb";
  import { fadeInImage } from "../utils/fadeInImage";
  import { mediaTitle } from "../utils/media";
  import "../../styles/ui/media-tile.css";

  interface Props {
    media: MediaItem;
    /** fills the width it is given, for grids */
    fluid?: boolean;
    finished?: boolean;
    /** how much was watched, from 0 to 1 */
    watched?: number;
    /** the line below the name */
    children: Snippet;
    /** buttons on top of the tile */
    actions: Snippet;
  }

  let { media, fluid = false, finished = false, watched = 0, children, actions }: Props = $props();

  /** undefined until we know whether there is one */
  let logo = $state.raw<ChosenLogo | null>();

  const title = $derived(mediaTitle(media));
  const art = $derived(media.backdrop_path || media.poster_path);

  $effect(() => {
    // one that couldn't be found may be there by now
    void connection.offline;
    getTitleLogo(media).then((found) => (logo = found));
  });
</script>

<!-- a backdrop with the title's logo -->
<div class={["media-tile wide", { finished, fluid }]}>
  <button type="button" class="media-tile-open" aria-label={title} onclick={() => emitAppEvent("openMediaDetail", media)}>
    {#if art}
      <img src={getImageUrl(art, "w780")} alt="" loading="lazy" decoding="async" {@attach fadeInImage} />
    {:else}
      <span class="media-tile-no-art"><i class="ri-film-line" aria-hidden="true"></i></span>
    {/if}
    <span class="media-tile-text">
      {#if logo}
        <img
          class={["media-tile-logo", { invert: logo.invert }]}
          src={getImageUrl(logo.file_path)}
          width={logoWidth(logo.aspect_ratio)}
          alt=""
          decoding="async"
        />
      {:else if logo === null}
        <strong>{title}</strong>
      {/if}
      {@render children()}
    </span>
    {#if watched > 0}
      <span class="media-tile-progress"><span style:width="{watched * 100}%"></span></span>
    {/if}
  </button>
  {@render actions()}
</div>
