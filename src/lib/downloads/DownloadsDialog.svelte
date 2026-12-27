<script lang="ts">
  import { emitAppEvent } from "../app/events";
  import { navigation } from "../app/navigation.svelte";
  import { playDownload } from "../player/startPlayback";
  import { watchProgressStore } from "../stores/watchProgressStore";
  import type { Download } from "../types/downloads";
  import type { MediaItem } from "../types/tmdb";
  import ConfirmDialog from "../ui/ConfirmDialog.svelte";
  import Notice from "../ui/Notice.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import { formatBytes, plural } from "../utils/format";
  import DownloadCard from "./DownloadCard.svelte";
  import DownloadOptions from "./DownloadOptions.svelte";
  import { groupByTitle, storageColors, sumSizes, type DownloadGroup } from "./downloadGroups";
  import { downloads } from "./downloadStore.svelte";
  import StorageBar from "./StorageBar.svelte";
  import "../../styles/downloads/downloads-dialog.css";

  let { onclose }: { onclose: () => void } = $props();

  let confirming = $state<"all" | "watched" | null>(null);

  const groups = $derived(groupByTitle(downloads.all));
  const stored = $derived(groups.filter(({ size }) => size > 0).sort((a, b) => b.size - a.size));
  const colors = $derived(storageColors(stored));
  const watched = $derived(downloads.finished.filter(({ id }) => $watchProgressStore[id]?.watched));
  const [amount, unit] = $derived(formatBytes(sumSizes(downloads.finished)).split(" "));

  function openTitle(media: MediaItem) {
    onclose();
    emitAppEvent("openMediaDetail", media);
  }

  function play(download: Download) {
    onclose();
    playDownload(download);
  }

  function chooseSource({ media, unsourced }: DownloadGroup) {
    onclose();
    navigation.openTitle(media, {
      kind: "download",
      episodes: unsourced.map(({ season, episode }) => ({ season, episode })),
    });
  }

  function remove(items: Download[]) {
    confirming = null;
    downloads.remove(items);
  }
</script>

{#snippet options()}
  <DownloadOptions
    ondeleteall={groups.length > 0 ? () => (confirming = "all") : undefined}
    watchedSize={sumSizes(watched)}
    ondeletewatched={() => (confirming = "watched")}
  />
{/snippet}

<TitledDialog title="Downloads" width="720px" actions={options} {onclose}>
  {#if stored.length > 0}
    <div class="storage">
      <strong>{amount} <small>{unit}</small></strong>
      <StorageBar groups={stored} {colors} />
    </div>
  {/if}
  {#if groups.length > 0}
    <ul class="download-cards">
      {#each groups as group (group.key)}
        <DownloadCard
          {group}
          color={colors.get(group.key)}
          onopen={() => openTitle(group.media)}
          onplay={play}
          onchoose={() => chooseSource(group)}
        />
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

{#if confirming === "all"}
  <ConfirmDialog
    title="Delete every download?"
    message="Their files are deleted and unfinished downloads are canceled. You can still stream everything, or download it again."
    confirmLabel="Delete all"
    oncancel={() => (confirming = null)}
    onconfirm={() => remove(downloads.all)}
  />
{:else if confirming === "watched"}
  <ConfirmDialog
    title="Delete {plural(watched.length, 'watched download')}?"
    message="This frees {formatBytes(sumSizes(watched))}. You can still stream everything, or download it again."
    confirmLabel="Delete watched"
    oncancel={() => (confirming = null)}
    onconfirm={() => remove(watched)}
  />
{/if}
