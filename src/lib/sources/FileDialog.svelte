<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { EpisodeTarget } from "../title/playTarget";
  import type { TitleState } from "../title/titleState.svelte";
  import type { MediaFile } from "../types/backend";
  import Button from "../ui/Button.svelte";
  import SegmentedControl from "../ui/SegmentedControl.svelte";
  import Select from "../ui/Select.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import { findDifferingPatterns, renderFilenameWithHighlights } from "../utils/fileNames";
  import { plural } from "../utils/format";
  import { episodeCode } from "../utils/media";
  import { FileMapping, type FileAssignment } from "./fileMapping.svelte";
  import FileRow from "./FileRow.svelte";
  import { confirmFace } from "./confirmFace";
  import "../../styles/sources/file-dialog.css";

  interface Props {
    title: TitleState;
    /** the episode the user wants to watch */
    target: EpisodeTarget;
    files: MediaFile[];
    /** the files are picked to be downloaded instead of played */
    downloading: boolean;
    onconfirm: (assignments: FileAssignment[]) => void;
    onclose: () => void;
  }

  let { title, target, files, downloading, onconfirm, onclose }: Props = $props();

  // more seasons than this don't fit next to each other
  const MAX_SEASON_BUTTONS = 3;

  const mapping = untrack(() => new FileMapping(title, files));
  const patterns = findDifferingPatterns(mapping.files.map(({ name }) => name));
  let season = $state(untrack(() => target.season));
  let matchedByName = $state(false);

  const isMovie = $derived(title.mediaType === "movie");
  const picking = $derived(!isMovie && mapping.selected.size > 0);
  const seasons = $derived(title.seasonNumbers.map((number) => ({ id: number, label: `Season ${number}` })));
  const played = $derived(mapping.fileOf(target) ? target : mapping.assignments()[0]);
  const face = $derived(confirmFace(downloading));
  const text = $derived.by(() => {
    if (isMovie) return { heading: "Choose the movie", hint: "This torrent holds several videos. Pick the right one." };
    return matchedByName
      ? { heading: "Check the episodes", hint: "Magnolia matched these files by their filename. Fix any that appear wrong." }
      : { heading: "Match the files", hint: "Their names say no episode. Select files, then pick the episode the first one holds." };
  });

  onMount(async () => {
    if (isMovie) return;
    await mapping.matchByName(target.season);
    matchedByName = mapping.episodes.size > 0;
  });

  function select(index: number, extend: boolean) {
    if (isMovie) mapping.selected.clear();
    mapping.toggle(index, !isMovie && extend);
  }

  function episodeOf(file: MediaFile) {
    const match = mapping.episodes.get(file);
    if (!match) return null;
    const episode = title.seasons[match.season]?.episodes.find(({ episode_number }) => episode_number === match.episode);
    return { season: match.season, number: match.episode, episode };
  }

  function confirm() {
    const [movieFile] = mapping.selected;
    onconfirm(isMovie && movieFile ? [{ file: movieFile, ...target }] : mapping.assignments());
  }
</script>

{#snippet footer()}
  {#if isMovie}
    <p>{plural(files.length, "file")}</p>
    <Button kind="main" icon={face.icon} disabled={mapping.selected.size === 0} onclick={confirm}>
      {face.label}
    </Button>
  {:else}
    <p>{mapping.episodes.size} of {plural(files.length, "file")} used</p>
    <Button kind="bare" disabled={mapping.episodes.size === 0} onclick={() => mapping.clear()}>Clear all</Button>
    <Button kind="main" icon={face.icon} disabled={!played} onclick={confirm}>
      Save and {face.label.toLowerCase()} {played && !downloading ? episodeCode(played.season, played.episode) : ""}
    </Button>
  {/if}
{/snippet}

<TitledDialog title={text.heading} subtitle={text.hint} width={isMovie ? "860px" : "1120px"} tall={!isMovie} {onclose} {footer}>
  <div class={["file-dialog", { picking }]}>
    <div class="file-list">
      {#each mapping.files as file, index (file.index)}
        <FileRow
          {file}
          nameParts={renderFilenameWithHighlights(file.name, patterns)}
          selected={mapping.selected.has(file)}
          match={isMovie ? undefined : episodeOf(file)}
          showStill={!picking}
          onselect={({ extend }) => select(index, extend)}
          onunassign={() => mapping.unassign(file)}
        />
      {/each}
    </div>

    {#if picking}
      <aside class="episode-picker">
        <h3>{plural(mapping.selected.size, "file")} selected</h3>
        <p>Pick the first episode, the other files follow in order.</p>
        {#if seasons.length > MAX_SEASON_BUTTONS}
          <Select label="Season" options={seasons} bind:value={season} />
        {:else}
          <SegmentedControl label="Season" options={seasons} bind:value={season} />
        {/if}
        <div class="episode-picker-grid">
          {#each { length: mapping.episodeCount(season) }, index}
            {const episode = $derived(index + 1)}
            {const holder = $derived(mapping.fileOf({ season, episode }))}
            <button
              type="button"
              class={{ used: holder, chosen: holder && mapping.selected.has(holder) }}
              title={holder?.name}
              onclick={() => mapping.assignSelected({ season, episode })}
            >
              {episode}
            </button>
          {/each}
        </div>
        <Button onclick={() => mapping.selected.clear()}>Done</Button>
      </aside>
    {/if}
  </div>
</TitledDialog>
