<script lang="ts">
  import { quickPlay } from "../player/startPlayback";
  import { myListStore } from "../stores/listStore";
  import { watchProgressStore } from "../stores/watchProgressStore";
  import type { MediaItem } from "../types/tmdb";
  import { titleKey } from "../utils/episodeKeys";
  import { mediaTitle, mediaTypeOf } from "../utils/media";

  interface Props {
    item: MediaItem;
    playLabel?: string;
    /** offers to remove the tile in place of the my list button */
    onremove?: () => void;
  }

  let { item, playLabel = "Play", onremove }: Props = $props();

  const mediaType = $derived(mediaTypeOf(item));
  const inMyList = $derived($myListStore.some((entry) => entry.id === item.id && entry.media_type === mediaType));
  const corner = $derived(
    onremove
      ? { label: "Remove from Recently watched", icon: "ri-close-line", run: onremove }
      : {
          label: inMyList ? "Remove from My List" : "Add to My List",
          icon: inMyList ? "ri-check-line" : "ri-add-line",
          run: () => myListStore.toggleItem({ ...item, media_type: mediaType }),
        },
  );

  let starting = false;

  async function play() {
    if (starting) return;
    starting = true;
    await quickPlay(item, $watchProgressStore[titleKey(item.id, mediaType)] ?? null);
    starting = false;
  }
</script>

<button type="button" class="media-tile-corner" aria-label={corner.label} title={corner.label} onclick={corner.run}>
  <i class={corner.icon} aria-hidden="true"></i>
</button>
<button type="button" class="media-tile-play" aria-label="{playLabel} {mediaTitle(item)}" title={playLabel} onclick={play}>
  <i class="ri-play-fill" aria-hidden="true"></i>
</button>
