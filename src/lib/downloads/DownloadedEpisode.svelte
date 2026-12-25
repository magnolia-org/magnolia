<script lang="ts">
  import type { Download } from "../types/downloads";
  import Button from "../ui/Button.svelte";
  import ConfirmButton from "../ui/ConfirmButton.svelte";
  import { formatBytes } from "../utils/format";
  import { episodeCode } from "../utils/media";
  import DownloadControl from "./DownloadControl.svelte";
  import { describeProgress } from "./downloadLabel";
  import { downloads } from "./downloadStore.svelte";

  /** unfinished ones can be watched too, while the rest arrives */
  let { download, onplay }: { download: Download; onplay: () => void } = $props();

  const code = $derived(episodeCode(download.season, download.episode));
  const done = $derived(download.state === "done");
</script>

<li class="downloaded-episode">
  <button type="button" title="Play {code}" onclick={onplay}>
    <span>{code}</span>
    <strong>{download.episode_name ?? "Episode"}</strong>
    <small>{done ? formatBytes(download.size) : describeProgress([download])}</small>
  </button>
  {#if done}
    <ConfirmButton label="Delete {code}" question="Delete?" onconfirm={() => downloads.remove([download])} />
  {:else}
    <Button kind="bare" size="small" icon="ri-close-line" label="Cancel {code}" onclick={() => downloads.remove([download])} />
    <DownloadControl small items={[download]} name={code} />
  {/if}
</li>
