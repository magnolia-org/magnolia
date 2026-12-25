<script lang="ts">
  import { slide } from "svelte/transition";
  import { getImageUrl } from "../api/tmdb";
  import type { Download } from "../types/downloads";
  import Button from "../ui/Button.svelte";
  import ConfirmButton from "../ui/ConfirmButton.svelte";
  import { formatBytes, formatBytesOf, plural, releaseYear } from "../utils/format";
  import { mediaTitle } from "../utils/media";
  import DownloadControl from "./DownloadControl.svelte";
  import DownloadedEpisode from "./DownloadedEpisode.svelte";
  import type { DownloadGroup } from "./downloadGroups";
  import { describeDownloads, hasFailed } from "./downloadLabel";
  import { downloads } from "./downloadStore.svelte";
  import "../../styles/downloads/download-card.css";

  interface Props {
    group: DownloadGroup;
    /** of its part in the storage bar */
    color: string | undefined;
    onopen: () => void;
    onplay: (download: Download) => void;
  }

  let { group, color, onopen, onplay }: Props = $props();

  const SLIDE_MS = 200;

  let expanded = $state(false);

  const { media, finished, unfinished, size, downloaded, totalSize } = $derived(group);
  const name = $derived(mediaTitle(media));
  const isMovie = $derived(group.mediaType === "movie");
  const everything = $derived([...unfinished, ...finished]);
  const sizeLabel = $derived.by(() => {
    if (unfinished.length > 0 && totalSize !== null) return formatBytesOf(downloaded, totalSize);
    return finished.length > 0 ? formatBytes(size) : "";
  });
  const about = $derived.by(() => {
    if (isMovie) return releaseYear(media);
    return finished.length > 0 ? plural(finished.length, "episode") : "";
  });
</script>

{#snippet episodesToggle()}
  <Button
    kind="bare"
    size="small"
    icon={expanded ? "ri-arrow-up-s-line" : "ri-arrow-down-s-line"}
    label={expanded ? "Hide the episodes" : "Show the episodes"}
    aria-expanded={expanded}
    onclick={() => (expanded = !expanded)}
  />
{/snippet}

<li class="download-card">
  <div class="download-card-main">
    {#if media.backdrop_path}
      <img class="download-card-art" src={getImageUrl(media.backdrop_path, "w1280")} alt="" />
    {/if}
    <button type="button" class="download-card-open" title="Go to {name}" onclick={onopen}>
      <strong>{name}</strong>
      {#if sizeLabel}
        <small class={{ stored: finished.length > 0 }} style:--color={color}>
          {[sizeLabel, about].filter(Boolean).join(", ")}
        </small>
      {/if}
      {#if unfinished.length > 0}
        <small class={{ failed: hasFailed(unfinished) }}>{describeDownloads(group)}</small>
      {/if}
    </button>
    {#if !isMovie && unfinished.length > 0}{@render episodesToggle()}{/if}
    <ConfirmButton label="Delete {name}" question="Delete?" onconfirm={() => downloads.remove(everything)} />
    {#if unfinished.length > 0}
      <DownloadControl items={unfinished} all={group.all} {name} />
    {:else if isMovie}
      <Button kind="main" icon="ri-play-fill" label="Play {name}" onclick={() => onplay(finished[0]!)} />
    {:else}
      {@render episodesToggle()}
    {/if}
  </div>
  {#if expanded}
    <ul transition:slide={{ duration: SLIDE_MS }}>
      {#each everything as download (download.id)}
        <DownloadedEpisode {download} onplay={() => onplay(download)} />
      {/each}
    </ul>
  {/if}
</li>
