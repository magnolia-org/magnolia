<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import type { MediaFile } from "../types/backend";
  import type { Episode } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import type { NamePart } from "../utils/fileNames";
  import { formatFileSize } from "../utils/fileNames";
  import { episodeCode } from "../utils/media";

  interface Props {
    file: MediaFile;
    nameParts: NamePart[];
    selected: boolean;
    /** leave out for a movie, which has no episodes to match */
    match?: { season: number; number: number; episode: Episode | undefined } | null;
    showStill?: boolean;
    onselect: (options: { extend: boolean }) => void;
    onunassign?: () => void;
  }

  let { file, nameParts, selected, match, showStill = true, onselect, onunassign }: Props = $props();
</script>

<div class={["file-row", { selected, "movie-file": match === undefined }]}>
  <button
    type="button"
    class="file-row-select"
    aria-pressed={selected}
    onclick={(event) => onselect({ extend: event.shiftKey })}
  >
    <span class="file-row-check"><i class="ri-check-line" aria-hidden="true"></i></span>
    <span class="file-row-name" title={file.name}>
      {#each nameParts as { text, highlighted }, index (index)}{#if highlighted}<mark>{text}</mark>{:else}{text}{/if}{/each}
      <small>{formatFileSize(file.size)}</small>
    </span>
  </button>
  {#if match}
    <i class="ri-arrow-right-line" aria-hidden="true"></i>
    <span class="file-row-episode">
      {#if showStill && match.episode?.still_path}
        <img src={getImageUrl(match.episode.still_path, "w300")} alt="" loading="lazy" />
      {/if}
      <em>{episodeCode(match.season, match.number)}</em>
      <span>{match.episode?.name ?? ""}</span>
    </span>
    <Button size="small" kind="bare" icon="ri-close-line" label="Don't use this file" onclick={onunassign} />
  {:else if match === null}
    <span class="file-row-unused">Not used</span>
  {/if}
</div>
