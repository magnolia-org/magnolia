<script lang="ts">
  import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { clearSubtitlePack, getSubtitlePackCoverage, importSubtitlePack, removePackSubtitle } from "../api/backend";
  import type { TitleState } from "../title/titleState.svelte";
  import type { SubtitleImport } from "../types/backend";
  import Button from "../ui/Button.svelte";
  import ConfirmDialog from "../ui/ConfirmDialog.svelte";
  import Popover from "../ui/Popover.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import { plural } from "../utils/format";
  import { mediaTitle } from "../utils/media";
  import SeasonCoverage from "./SeasonCoverage.svelte";
  import "../../styles/ui/menu.css";

  let { title, onclose }: { title: TitleState; onclose: () => void } = $props();

  const EXTENSIONS = ["srt", "ass", "ssa", "vtt", "sub", "zip"];
  const showId = $derived(title.media.id);

  let coverage = $state.raw<Record<string, number[]>>({});
  let importing = $state(false);
  let lastImport = $state.raw<SubtitleImport | null>(null);
  let confirmingClear = $state(false);

  const isEmpty = $derived(Object.values(coverage).every((episodes) => episodes.length === 0));
  const importSummary = $derived.by(() => {
    if (!lastImport) return "Files are matched by name, such as S01E02 or 1x02.";
    const { imported, skipped, errors } = lastImport;
    return [
      `${plural(imported, "subtitle")} imported`,
      skipped > 0 ? `${skipped} skipped because their name says no episode` : "",
      errors.length > 0 ? `${errors.length} failed` : "",
    ]
      .filter(Boolean)
      .join(", ");
  });

  onMount(loadCoverage);

  async function loadCoverage() {
    try {
      coverage = await getSubtitlePackCoverage(showId);
    } catch (error) {
      console.error("failed to load the subtitle packs:", error);
    }
  }

  async function importFrom(kind: "files" | "folder") {
    const picked = await openFileDialog(
      kind === "folder" ? { directory: true } : { multiple: true, filters: [{ name: "Subtitles", extensions: EXTENSIONS }] },
    );
    if (!picked) return;
    importing = true;
    try {
      lastImport = await importSubtitlePack(showId, [picked].flat());
    } catch (error) {
      console.error("failed to import subtitles:", error);
      lastImport = { imported: 0, skipped: 0, errors: [String(error)] };
    }
    importing = false;
    await loadCoverage();
  }

  async function change(action: Promise<void>) {
    lastImport = null;
    await action.catch((error) => console.error("failed to remove subtitles:", error));
    await loadCoverage();
  }
</script>

{#snippet actions()}
  <Popover align="end" width="248px">
    {#snippet trigger({ open, toggle })}
      <Button
        kind="main"
        icon="ri-download-2-line"
        disabled={importing}
        aria-haspopup="menu"
        aria-expanded={open}
        onclick={toggle}
      >
        {importing ? "Importing" : "Import"}<i class="ri-arrow-down-s-line" aria-hidden="true"></i>
      </Button>
    {/snippet}
    {#snippet children({ close })}
      {#each [["files", "Files", "Subtitles or .zip", "ri-file-text-line"], ["folder", "Folder", "Everything inside", "ri-folder-open-line"]] as const as [kind, label, hint, icon] (kind)}
        <button
          type="button"
          class="menu-row"
          role="menuitem"
          onclick={() => {
            close();
            importFrom(kind);
          }}
        >
          <i class={icon} aria-hidden="true"></i><span>{label}</span><small>{hint}</small>
        </button>
      {/each}
    {/snippet}
  </Popover>
{/snippet}

{#snippet footer()}
  <p role="status" title={lastImport?.errors.join("\n")}>{importSummary}</p>
  {#if !isEmpty}<Button size="small" kind="danger" onclick={() => (confirmingClear = true)}>Remove all</Button>{/if}
{/snippet}

<TitledDialog title="Subtitle packs" subtitle={mediaTitle(title.details ?? title.media)} {actions} {footer} {onclose}>
  <div class="season-coverages">
    {#each title.seasonNumbers as season (season)}
      <SeasonCoverage
        {season}
        episodes={title.episodesBySeason.get(season) ?? []}
        covered={new Set(coverage[season])}
        noun="subtitles"
      >
        {#snippet row({ number })}
          {#if coverage[season]?.includes(number)}
            <span class="coverage-status">
              <i class="ri-closed-captioning-line" aria-hidden="true"></i>Added
              <span class="coverage-action">
                <Button
                  size="small"
                  kind="bare"
                  icon="ri-delete-bin-line"
                  label="Remove subtitle"
                  onclick={() => change(removePackSubtitle(showId, season, number))}
                />
              </span>
            </span>
          {:else}
            <span class="coverage-status">No subtitles</span>
          {/if}
        {/snippet}
      </SeasonCoverage>
    {/each}
  </div>
</TitledDialog>

{#if confirmingClear}
  <ConfirmDialog
    title="Remove all subtitles?"
    message="Every subtitle imported for this show will be removed from Magnolia. The files you imported them from stay."
    confirmLabel="Remove all"
    oncancel={() => (confirmingClear = false)}
    onconfirm={() => {
      confirmingClear = false;
      change(clearSubtitlePack(showId));
    }}
  />
{/if}
