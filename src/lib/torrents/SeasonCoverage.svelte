<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import type { ListedEpisode } from "../title/episodes";
  import Button from "../ui/Button.svelte";
  import "../../styles/torrents/season-coverage.css";

  interface Props {
    season: number;
    episodes: ListedEpisode[];
    /** episode numbers that have the thing in question */
    covered: Set<number>;
    /** what they have, like "a torrent" */
    noun: string;
    open?: boolean;
    /** a button for the whole season */
    action?: Snippet;
    /** shown above the episodes, also while they are folded away */
    children?: Snippet;
    /** the end of an episode's row */
    row: Snippet<[ListedEpisode]>;
  }

  let { season, episodes, covered, noun, open = false, action, children, row }: Props = $props();

  let expanded = $state(untrack(() => open));

  const count = $derived(episodes.filter(({ number }) => covered.has(number)).length);
  const complete = $derived(count > 0 && count === episodes.length);
  const summary = $derived.by(() => {
    if (complete) return `All ${count} episodes have ${noun}`;
    if (count === 0) return `None of the ${episodes.length} episodes has ${noun}`;
    return `${count} of ${episodes.length} episodes ${count === 1 ? "has" : "have"} ${noun}`;
  });
</script>

<article class="season-coverage">
  <header>
    {#if complete}
      <i class="season-coverage-complete ri-checkbox-circle-fill" aria-hidden="true"></i>
    {:else}
      <span class="season-coverage-ring" style:--ring-progress="{(count / Math.max(1, episodes.length)) * 100}%">{count}</span>
    {/if}
    <div>
      <h3>Season {season}</h3>
      <p>{summary}</p>
    </div>
    {@render action?.()}
    <Button
      size="small"
      kind="bare"
      icon={expanded ? "ri-arrow-up-s-line" : "ri-arrow-down-s-line"}
      label={expanded ? "Hide episodes" : "Show episodes"}
      aria-expanded={expanded}
      onclick={() => (expanded = !expanded)}
    />
  </header>
  {@render children?.()}
  {#if expanded}
    <ul>
      {#each episodes as episode (episode.number)}
        <li><em>E{episode.numberLabel}</em><span>{episode.name}</span>{@render row(episode)}</li>
      {/each}
    </ul>
  {/if}
</article>
