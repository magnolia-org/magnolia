<script lang="ts">
  import { watchProgressStore } from "../stores/watchProgressStore";
  import { secondsLeft, watchedFraction } from "../title/episodes";
  import type { HistoryItem } from "../types/backend";
  import type { MediaItem } from "../types/tmdb";
  import { titleKey } from "../utils/episodeKeys";
  import { formatTimeLeft, releaseYear } from "../utils/format";
  import { episodeCode, mediaTypeOf, withoutPosition } from "../utils/media";
  import ArtTile from "./ArtTile.svelte";
  import Score from "./Score.svelte";
  import TileActions from "./TileActions.svelte";

  interface Props {
    item: MediaItem;
    /** shows how far the title was watched instead of its year and rating */
    history?: HistoryItem;
    onremove?: () => void;
  }

  let { item, history, onremove }: Props = $props();

  // a position this early is not worth showing
  const MIN_PROGRESS_SECONDS = 60;

  const media = $derived({ ...withoutPosition(item), media_type: mediaTypeOf(item) });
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
</script>

<ArtTile {media} finished={history?.finished} watched={watchedFraction(progress)}>
  {#if history?.finished}
    <span class="media-tile-watched"><i class="ri-checkbox-circle-fill" aria-hidden="true"></i>Watched</span>
  {:else if position}
    {position}
  {:else}
    {releaseYear(item) ?? ""}<Score value={item.vote_average} />
  {/if}
  {#snippet actions()}<TileActions item={media} playLabel={progress ? "Resume" : "Play"} {onremove} />{/snippet}
</ArtTile>
