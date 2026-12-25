<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import Button from "../ui/Button.svelte";
  import { mediaTitle } from "../utils/media";
  import DownloadControl from "./DownloadControl.svelte";
  import type { DownloadGroup } from "./downloadGroups";
  import { describeDownloads, hasFailed } from "./downloadLabel";
  import { downloads } from "./downloadStore.svelte";

  /** a title that still downloads */
  let { group, onopen }: { group: DownloadGroup; onopen: () => void } = $props();

  const name = $derived(mediaTitle(group.media));
  const art = $derived(group.media.backdrop_path || group.media.poster_path);
</script>

<li class={["downloads-menu-row", { failed: hasFailed(group.unfinished) }]}>
  <button type="button" class="downloads-menu-open" onclick={onopen}>
    <span class="downloads-menu-art">
      {#if art}<img src={getImageUrl(art, "w300")} alt="" />{:else}<i class="ri-film-line" aria-hidden="true"></i>{/if}
    </span>
    <span>
      <strong>{name}</strong>
      <small>{describeDownloads(group)}</small>
    </span>
  </button>
  <Button
    kind="bare"
    size="small"
    icon="ri-close-line"
    label="Cancel {name}"
    onclick={() => downloads.remove(group.unfinished)}
  />
  <DownloadControl items={group.unfinished} all={group.all} {name} />
</li>
