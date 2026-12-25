<script lang="ts">
  import { fade } from "svelte/transition";
  import SettingRow from "../settings/SettingRow.svelte";
  import { openModal } from "../stores/modalStore";
  import Button from "../ui/Button.svelte";
  import Popover from "../ui/Popover.svelte";
  import ProgressRing from "../ui/ProgressRing.svelte";
  import { groupByTitle } from "./downloadGroups";
  import { downloadedFraction, percent } from "./downloadLabel";
  import DownloadsMenuRow from "./DownloadsMenuRow.svelte";
  import { downloads } from "./downloadStore.svelte";
  import "../../styles/downloads/downloads-menu.css";

  const FADE_MS = 150;

  const running = $derived(downloads.running);
  const groups = $derived(groupByTitle(downloads.all).filter(({ unfinished }) => unfinished.length > 0));
  /** finished episodes count too, or the ring would jump back whenever one is done */
  const progressing = $derived(
    groups.filter(({ unfinished }) => unfinished.some(({ state }) => state === "queued")).flatMap(({ all }) => all),
  );

  function openAll() {
    downloads.menuOpen = false;
    openModal("downloads");
  }
</script>

<!-- the last one may finish while the menu is open -->
{#if groups.length > 0 || downloads.menuOpen}
  <div class="downloads-menu titlebar-menu" transition:fade={{ duration: FADE_MS }}>
    <Popover bind:open={downloads.menuOpen} align="end" width="400px" role="dialog">
      {#snippet trigger({ open, toggle })}
        <Button
          kind="bare"
          icon={running.length > 0 ? "ri-arrow-down-line" : "ri-download-2-line"}
          label={running.length > 0 ? `Downloads, ${percent(progressing)}` : "Downloads"}
          aria-haspopup="dialog"
          aria-expanded={open}
          onclick={toggle}
        />
        {#if running.length > 0}<ProgressRing value={downloadedFraction(progressing)} />{/if}
      {/snippet}
      {#snippet children()}
        <header>
          <h3>Downloads</h3>
          {#if running.length > 0 && groups.length > 1}
            <Button size="small" kind="bare" onclick={() => downloads.pause(running)}>Pause all</Button>
          {:else if groups.length > 1}
            <Button size="small" kind="bare" onclick={() => downloads.resume(downloads.unfinished)}>Resume all</Button>
          {/if}
        </header>
        {#if groups.length > 0}
          <ul>
            {#each groups as group (group.key)}<DownloadsMenuRow {group} onopen={openAll} />{/each}
          </ul>
        {:else}
          <p class="downloads-menu-empty">Everything is downloaded.</p>
        {/if}
        <div class="setting-group">
          <SettingRow icon="ri-folder-download-line" label="All downloads" onclick={openAll}>
            <small>{downloads.finished.length || ""}<i class="ri-arrow-right-s-line" aria-hidden="true"></i></small>
          </SettingRow>
        </div>
      {/snippet}
    </Popover>
  </div>
{/if}
