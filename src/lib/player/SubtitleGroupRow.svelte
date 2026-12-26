<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import type { Language } from "../utils/languages";
  import Score from "../ui/Score.svelte";
  import { describePopularity, shortCount, type SubtitleChoice, type SubtitleGroup } from "./trackChoices";

  interface Props {
    group: SubtitleGroup;
    /** the id of the chosen subtitles, which may be in another group */
    chosen: string;
    onchoose: (choice: SubtitleChoice) => void;
    flag: Snippet<[Language | null]>;
  }

  let { group, chosen, onchoose, flag }: Props = $props();

  const only = $derived(group.choices.length === 1 ? group.choices[0]! : null);
  const hasChosen = $derived(group.choices.some(({ id }) => id === chosen));
  // the language in use starts open, and choosing in it doesn't move anything
  let open = $state(untrack(() => hasChosen));
</script>

{#snippet about({ kind, online }: SubtitleChoice)}
  {#if kind}<em class="subtitle-kind">{kind}</em>{/if}
  {#if online && (online.rating || online.downloads)}
    <span class="subtitle-popularity" title={describePopularity(online)}>
      {#if online.rating}
        <Score value={online.rating} />
        {#if online.votes}<small>({online.votes})</small>{/if}
      {:else}
        <small><i class="ri-download-line" aria-hidden="true"></i>{shortCount(online.downloads)}</small>
      {/if}
    </span>
  {/if}
{/snippet}

{#if only}
  <button
    type="button"
    class="menu-row"
    aria-pressed={hasChosen}
    title={only.tooltip}
    onclick={() => onchoose(only)}
  >
    {@render flag(group.language)}
    <span>{group.language?.name ?? only.label}</span>
    {#if group.language && only.label !== group.language.name}<small>{only.label}</small>{/if}
    {@render about(only)}
    {#if hasChosen}<i class="ri-check-line" aria-hidden="true"></i>{/if}
  </button>
{:else}
  <button type="button" class="menu-row subtitle-language" aria-expanded={open} onclick={() => (open = !open)}>
    {@render flag(group.language)}
    <span>{group.language?.name}</span>
    {#if hasChosen && !open}<i class="ri-check-line" aria-hidden="true"></i>{/if}
    <small aria-label="{group.choices.length} subtitles">{group.choices.length}</small>
    <i class="ri-arrow-down-s-line" aria-hidden="true"></i>
  </button>
  {#if open}
    <div class="subtitle-choices">
      {#each group.choices as choice (choice.id)}
        <button
          type="button"
          class="menu-row"
          aria-pressed={choice.id === chosen}
          title={choice.tooltip}
          onclick={() => onchoose(choice)}
        >
          <span>{choice.label}</span>
          {@render about(choice)}
          {#if choice.id === chosen}<i class="ri-check-line" aria-hidden="true"></i>{/if}
        </button>
      {/each}
    </div>
  {/if}
{/if}
