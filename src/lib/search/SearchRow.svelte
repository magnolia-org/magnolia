<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import { connection } from "../offline/connection.svelte";
  import { library } from "../offline/library.svelte";
  import type { MediaItem } from "../types/tmdb";
  import Score from "../ui/Score.svelte";
  import { fadeInImage } from "../utils/fadeInImage";
  import { plural, releaseYear } from "../utils/format";
  import { mediaTitle, mediaTypeOf } from "../utils/media";
  import "../../styles/search/search-row.css";

  interface Props {
    title: MediaItem;
    id: string;
    /** a slimmer row without the poster, for titles opened before */
    recent: boolean;
    highlighted: boolean;
    onpoint: () => void;
    onopen: () => void;
  }

  let { title, id, recent, highlighted, onpoint, onopen }: Props = $props();

  const isMovie = $derived(mediaTypeOf(title) === "movie");
  const episodeCount = $derived(connection.offline && !isMovie ? library.find(title)?.episodeCount : undefined);
  const facts = $derived(
    [isMovie ? "Movie" : "Show", episodeCount ? plural(episodeCount, "episode") : releaseYear(title)]
      .filter(Boolean)
      .join(", "),
  );
</script>

<!-- pointermove, as pointerenter also fires when the list scrolls under a resting pointer -->
<button
  type="button"
  role="option"
  tabindex="-1"
  class={["search-row", { recent, highlighted }]}
  {id}
  aria-selected={highlighted}
  onpointermove={onpoint}
  onclick={onopen}
>
  {#if recent}
    <i class="ri-search-line" aria-hidden="true"></i>
  {:else if title.poster_path}
    <img src={getImageUrl(title.poster_path, "w92")} alt="" decoding="async" {@attach fadeInImage} />
  {:else}
    <span class="search-row-no-poster"><i class={isMovie ? "ri-film-line" : "ri-tv-line"} aria-hidden="true"></i></span>
  {/if}
  <span class="search-row-text"><strong>{mediaTitle(title)}</strong><small>{facts}</small></span>
  {#if !recent}<Score value={title.vote_average} />{/if}
</button>
