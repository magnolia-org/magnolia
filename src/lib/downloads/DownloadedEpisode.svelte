<script lang="ts">
  import { watchProgressStore } from "../stores/watchProgressStore";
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
  const unsourced = $derived(download.state === "unsourced");
  const watched = $derived(done && Boolean($watchProgressStore[download.id]?.watched));
  const status = $derived.by(() => {
    if (unsourced) return "Needs a source";
    return done ? formatBytes(download.size) : describeProgress([download]);
  });
</script>

<li class={["downloaded-episode", { watched }]}>
  <button type="button" title={unsourced ? undefined : `Play ${code}`} disabled={unsourced} onclick={onplay}>
    <span>{code}</span>
    <strong>{download.episode_name ?? "Episode"}</strong>
    <small>
      {#if watched}<i class="ri-check-line" title="Watched"></i>{/if}
      {status}
    </small>
  </button>
  {#if done}
    <ConfirmButton label="Delete {code}" question="Delete?" onconfirm={() => downloads.remove([download])} />
  {:else}
    <Button kind="bare" size="small" icon="ri-close-line" label="Cancel {code}" onclick={() => downloads.remove([download])} />
    {#if !unsourced}<DownloadControl small items={[download]} name={code} />{/if}
  {/if}
</li>
