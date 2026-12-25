<script lang="ts">
  import { emitAppEvent } from "../app/events";
  import { playRemembered } from "../player/startPlayback";
  import type { Download } from "../types/downloads";
  import type { MediaItem } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import ConfirmDialog from "../ui/ConfirmDialog.svelte";
  import Notice from "../ui/Notice.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import { formatBytes } from "../utils/format";
  import DownloadCard from "./DownloadCard.svelte";
  import { groupByTitle, storageColors } from "./downloadGroups";
  import { downloads } from "./downloadStore.svelte";
  import "../../styles/downloads/downloads-dialog.css";

  let { onclose }: { onclose: () => void } = $props();

  let confirmingDelete = $state(false);

  const groups = $derived(groupByTitle(downloads.all));
  const stored = $derived(groups.filter(({ size }) => size > 0).sort((a, b) => b.size - a.size));
  const colors = $derived(storageColors(stored));
  const [amount, unit] = $derived(formatBytes(stored.reduce((sum, { size }) => sum + size, 0)).split(" "));

  function openTitle(media: MediaItem) {
    onclose();
    emitAppEvent("openMediaDetail", media);
  }

  function play({ media_id, media_type: mediaType, media, season, episode }: Download) {
    const isMovie = mediaType === "movie";
    onclose();
    playRemembered({
      media: { ...media, id: media_id, media_type: mediaType },
      mediaType,
      season: isMovie ? null : season,
      episode: isMovie ? null : episode,
    });
  }

  function deleteAll() {
    confirmingDelete = false;
    downloads.remove(downloads.all);
  }
</script>

{#snippet deleteButton()}
  {#if groups.length > 0}
    <Button kind="bare" icon="ri-delete-bin-line" onclick={() => (confirmingDelete = true)}>Delete all</Button>
  {/if}
{/snippet}

<TitledDialog title="Downloads" width="720px" actions={deleteButton} {onclose}>
  {#if stored.length > 0}
    <div class="storage">
      <strong>{amount} <small>{unit}</small></strong>
      <div class="storage-bar" aria-hidden="true">
        {#each stored as { key, size } (key)}<i style:--share={size} style:--color={colors.get(key)}></i>{/each}
      </div>
    </div>
  {/if}
  {#if groups.length > 0}
    <ul class="download-cards">
      {#each groups as group (group.key)}
        <DownloadCard {group} color={colors.get(group.key)} onopen={() => openTitle(group.media)} onplay={play} />
      {/each}
    </ul>
  {:else}
    <Notice
      icon="ri-folder-download-line"
      title="Nothing downloaded yet"
      text="Open a movie or a show and download it, one episode or a whole season at a time."
    />
  {/if}
</TitledDialog>

{#if confirmingDelete}
  <ConfirmDialog
    title="Delete every download?"
    message="Their files are deleted and unfinished downloads are canceled. You can still stream everything, or download it again."
    confirmLabel="Delete all"
    oncancel={() => (confirmingDelete = false)}
    onconfirm={deleteAll}
  />
{/if}
