<script lang="ts">
  import { playback } from "../player/playbackSession.svelte";
  import { settings } from "../stores/settingsStore.svelte";
  import Button from "../ui/Button.svelte";
  import Countdown from "../ui/Countdown.svelte";
  import Toast from "../ui/Toast.svelte";
  import { formatBytes, plural } from "../utils/format";
  import { episodeCode, mediaTitle } from "../utils/media";
  import { sumSizes } from "./downloadGroups";
  import { downloads } from "./downloadStore.svelte";

  /** how long the user has to keep what was watched */
  const KEEP_MS = 8000;

  // the next episodes are found through the download, so it stays until that is done
  const watched = $derived(downloads.finished.filter((download) => download.to_delete && !download.next_wanted));
  const visible = $derived(settings.values.delete_watched && watched.length > 0 && !playback.player && !playback.loading);
  // the downloads change all the time, which must not start the countdown over
  const watchedIds = $derived(watched.map(({ id }) => id).join());
  const name = $derived.by(() => {
    const [first] = watched;
    if (!first) return "";
    if (watched.length > 1) {
      return plural(watched.length, watched.some(({ media_type }) => media_type === "movie") ? "download" : "episode");
    }
    return first.media_type === "movie" ? mediaTitle(first.media) : episodeCode(first.season, first.episode);
  });

  $effect(() => {
    void watchedIds;
    if (!visible) return;
    const timer = setTimeout(() => downloads.remove(watched), KEEP_MS);
    return () => clearTimeout(timer);
  });
</script>

{#if visible}
  <Toast icon="ri-delete-bin-line" title="Deleting {name}" text="Frees {formatBytes(sumSizes(watched))}" width="320px">
    <Button size="small" onclick={() => downloads.keep(watched)}>
      {#key watchedIds}<Countdown duration={KEEP_MS} />{/key}
      Keep
    </Button>
  </Toast>
{/if}
