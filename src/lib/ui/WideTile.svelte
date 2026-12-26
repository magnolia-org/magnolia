<script lang="ts">
  import { getTitleLogo, type LogoImage } from "../api/titleLogos";
  import { getImageUrl } from "../api/tmdb";
  import { emitAppEvent } from "../app/events";
  import { watchProgressStore } from "../stores/watchProgressStore";
  import { secondsLeft, watchedFraction } from "../title/episodes";
  import type { HistoryItem } from "../types/backend";
  import type { MediaItem } from "../types/tmdb";
  import { titleKey } from "../utils/episodeKeys";
  import { fadeInImage } from "../utils/fadeInImage";
  import { formatTimeLeft, releaseYear } from "../utils/format";
  import { episodeCode, mediaTitle, mediaTypeOf, withoutPosition } from "../utils/media";
  import Score from "./Score.svelte";
  import TileActions from "./TileActions.svelte";
  import "../../styles/ui/media-tile.css";

  interface Props {
    item: MediaItem;
    /** shows how far the title was watched instead of its year and rating */
    history?: HistoryItem;
    onremove?: () => void;
  }

  let { item, history, onremove }: Props = $props();

  // a position this early is not worth showing
  const MIN_PROGRESS_SECONDS = 60;

  /** undefined until we know whether there is one */
  let logo = $state.raw<LogoImage | null>();

  const media = $derived({ ...withoutPosition(item), media_type: mediaTypeOf(item) });
  const title = $derived(mediaTitle(item));
  const art = $derived(item.backdrop_path || item.poster_path);
  const progress = $derived(
    history && !history.finished ? ($watchProgressStore[titleKey(media.id, media.media_type)] ?? history) : undefined,
  );
  const position = $derived.by(() => {
    if (!progress) return "";
    const { currentSeason, currentEpisode, currentTimestamp = 0 } = progress;
    const left = currentTimestamp > MIN_PROGRESS_SECONDS ? secondsLeft(progress) : 0;
    return [
      currentSeason && currentEpisode ? episodeCode(currentSeason, currentEpisode) : "",
      left > 0 ? formatTimeLeft(left) : "",
    ]
      .filter(Boolean)
      .join(", ");
  });

  $effect(() => {
    getTitleLogo(media).then((found) => (logo = found));
  });
</script>

<div class={["media-tile wide", { finished: history?.finished }]}>
  <button type="button" class="media-tile-open" aria-label={title} onclick={() => emitAppEvent("openMediaDetail", media)}>
    {#if art}
      <img src={getImageUrl(art, "w780")} alt="" loading="lazy" decoding="async" {@attach fadeInImage} />
    {:else}
      <span class="media-tile-no-art"><i class="ri-film-line" aria-hidden="true"></i></span>
    {/if}
    <span class="media-tile-text">
      {#if logo}
        <img class={["media-tile-logo", { invert: logo.invert }]} src={logo.url} width={logo.width} alt="" decoding="async" />
      {:else if logo === null}
        <strong>{title}</strong>
      {/if}
      {#if history?.finished}
        <span class="media-tile-watched"><i class="ri-checkbox-circle-fill" aria-hidden="true"></i>Watched</span>
      {:else if position}
        {position}
      {:else}
        {releaseYear(item) ?? ""}<Score value={item.vote_average} />
      {/if}
    </span>
    {#if progress && watchedFraction(progress) > 0}
      <span class="media-tile-progress"><span style:width="{watchedFraction(progress) * 100}%"></span></span>
    {/if}
  </button>
  <TileActions item={media} playLabel={progress ? "Resume" : "Play"} {onremove} />
</div>
