<script lang="ts">
  import type { SearchJob } from "../types/search";
  import Popover from "../ui/Popover.svelte";
  import { progressByTracker, type Tracker, type TrackerChoice } from "./trackerChoice.svelte";
  import "../../styles/ui/menu.css";
  import "../../styles/ui/select.css";

  interface Props {
    choice: TrackerChoice;
    jobs: SearchJob[];
    searching: boolean;
    onchange: () => void;
  }

  let { choice, jobs, searching, onchange }: Props = $props();

  const automatic = $derived(choice.chosen.length === 0);
  const progress = $derived(progressByTracker(jobs));
  const finished = $derived([...progress.values()].filter((tracker) => tracker.finished).length);

  function status({ id, isAnime }: Tracker): string {
    const tracker = progress.get(id);
    if (!tracker) return isAnime ? "Anime, not searched" : "Not searched";
    if (!tracker.finished) return "Searching";
    return tracker.failed ? "No answer" : `${tracker.found} found`;
  }
</script>

<Popover align="end" width="320px">
  {#snippet trigger({ open, toggle })}
    <button type="button" class="select-trigger" aria-haspopup="menu" aria-expanded={open} onclick={toggle}>
      {#if searching && progress.size > 0}
        <span>{finished} of {progress.size} trackers</span>
      {:else}
        <span>Trackers</span><small>{automatic ? "Auto" : `${choice.chosen.length} chosen`}</small>
      {/if}
      <i class="ri-arrow-down-s-line" aria-hidden="true"></i>
    </button>
  {/snippet}
  {#snippet children()}
    <button
      type="button"
      class="menu-row"
      role="menuitemradio"
      aria-checked={automatic}
      onclick={() => {
        choice.chooseAutomatic();
        onchange();
      }}
    >
      <i class="ri-sparkling-line" aria-hidden="true"></i><span>Automatic</span>
      {#if automatic}<i class="ri-check-line" aria-hidden="true"></i>{/if}
    </button>
    <hr class="menu-divider" />
    {#each choice.installed as tracker (tracker.id)}
      {const failed = $derived(progress.get(tracker.id)?.failed)}
      <button
        type="button"
        class="menu-row"
        role="menuitemcheckbox"
        aria-checked={choice.chosen.includes(tracker.id)}
        onclick={() => {
          choice.toggle(tracker.id);
          onchange();
        }}
      >
        <i class={failed ? "ri-error-warning-line" : "ri-global-line"} aria-hidden="true"></i>
        <span>{tracker.name}</span>
        <small class={{ warn: failed }}>{status(tracker)}</small>
        {#if choice.chosen.includes(tracker.id)}<i class="ri-check-line" aria-hidden="true"></i>{/if}
      </button>
    {/each}
  {/snippet}
</Popover>
