<script lang="ts">
  import Button from "../ui/Button.svelte";
  import type { Language } from "../utils/languages";
  import type { Player } from "./player.svelte";
  import { formatOffset } from "./playerShortcuts";
  import PlayerPanel from "./PlayerPanel.svelte";
  import SubtitleGroupRow from "./SubtitleGroupRow.svelte";
  import "../../styles/ui/menu.css";
  import "../../styles/player/tracks-panel.css";

  let { player }: { player: Player } = $props();

  const { tracks } = $derived(player);
  const mini = $derived(player.window.mini);
  const syncLabel = $derived.by(() => {
    const status = tracks.syncStatus;
    if (!status) return "";
    if (status.state === "moved") return `Synced ${formatOffset(status.seconds)}`;
    if (status.state === "listening") return status.is_waiting ? "Waiting for download" : "Syncing...";
    return { in_time: "In sync", failed: "Couldn't sync" }[status.state];
  });
  const tools = $derived([
    { label: "Load a file", icon: "ri-folder-open-line", run: () => tracks.loadSubtitleFile() },
    ...(tracks.canFindMore
      ? [{
          label: tracks.finding ? "Searching" : "Find more",
          icon: "ri-download-cloud-line",
          disabled: tracks.finding,
          run: () => tracks.findMore(),
        }]
      : []),
    { label: "Subtitle style", icon: "ri-settings-4-line", run: () => (player.panel = "subtitleStyle") },
  ]);
</script>

{#snippet flag(language: Language | null)}
  {#if language?.flag}<img src={language.flag} alt="" />{/if}
{/snippet}

{#snippet headingTools()}
  {#each tools as { label, icon, run, ...rest } (icon)}
    <Button kind="bare" size="small" {icon} {label} onclick={run} {...rest} />
  {/each}
{/snippet}

<PlayerPanel {player} label="Audio and subtitles" width="580px" actions={mini ? headingTools : undefined}>
  <div class="tracks">
    <div class="tracks-column">
      <h3>Audio</h3>
      <div class="tracks-list">
        {#each tracks.audio as choice (choice.track.id)}
          <button
            type="button"
            class="menu-row"
            aria-pressed={choice.track.selected}
            title={choice.track.title || undefined}
            onclick={() => tracks.chooseAudio(choice)}
          >
            {@render flag(choice.language)}
            <span>{choice.name}</span>
            <small>{choice.detail}</small>
            {#if choice.track.selected}<i class="ri-check-line" aria-hidden="true"></i>{/if}
          </button>
        {:else}
          <p class="tracks-empty">This video has no sound.</p>
        {/each}
      </div>
    </div>

    <div class="tracks-column">
      <h3>Subtitles{#if syncLabel}<small role="status">{syncLabel}</small>{/if}</h3>
      <div class="tracks-list">
        <button
          type="button"
          class="menu-row"
          aria-pressed={tracks.subtitlesOff}
          onclick={() => tracks.chooseSubtitle(null)}
        >
          <span>Off</span>
          {#if tracks.subtitlesOff}<i class="ri-check-line" aria-hidden="true"></i>{/if}
        </button>
        {#each tracks.subtitleGroups as group (group.key)}
          <SubtitleGroupRow {group} chosen={tracks.chosenSubtitle} onchoose={(choice) => tracks.chooseSubtitle(choice)} {flag} />
        {/each}
      </div>
    </div>
  </div>

  {#if !mini}
    <footer class="tracks-tools">
      {#each tools as { label, icon, run, ...rest } (icon)}
        <Button size="small" {icon} onclick={run} {...rest}>{label}</Button>
      {/each}
    </footer>
  {/if}
</PlayerPanel>
