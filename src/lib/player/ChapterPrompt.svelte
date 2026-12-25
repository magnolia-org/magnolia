<script lang="ts">
  import { fade } from "svelte/transition";
  import { getImageUrl } from "../api/tmdb";
  import Button from "../ui/Button.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import { episodeCode } from "../utils/media";
  import { SKIP_PROMPT_MS } from "./chapterPrompts.svelte";
  import type { Player } from "./player.svelte";
  import "../../styles/player/chapter-prompt.css";

  let { player }: { player: Player } = $props();

  const { prompts } = $derived(player);
  const mini = $derived(player.window.mini);
  const next = $derived(prompts.nextEpisode);
  const skippable = $derived(prompts.countingDown || player.controls.visible ? prompts.skippable : null);
</script>

{#if next && !mini}
  <section class="player-prompt next-episode" aria-label="Next episode" transition:fade={{ duration: 180 }}>
    <span class="next-episode-still">
      {#if next.episode.still_path}<img src={getImageUrl(next.episode.still_path, "w300")} alt="" />{/if}
    </span>
    <div>
      <p>Next, {episodeCode(next.season, next.numberLabel)}</p>
      <h3 title={next.name}>{next.name}</h3>
      <div class="next-episode-actions">
        <Button icon="ri-play-fill" onclick={() => player.playNext()}>Play <KeyHint key="Enter" /></Button>
        {#if prompts.skippable}<Button kind="bare" onclick={() => prompts.skip()}>Skip credits</Button>{/if}
      </div>
    </div>
  </section>
{:else if next}
  <div class="player-prompt" transition:fade={{ duration: 180 }}>
    <Button kind="solid" size="small" icon="ri-skip-forward-fill" onclick={() => player.playNext()}>Next episode</Button>
  </div>
{:else if skippable}
  <div class="player-prompt" transition:fade={{ duration: 180 }}>
    <Button kind="solid" size={mini ? "small" : "medium"} onclick={() => prompts.skip()}>
      Skip {skippable.title}
      {#if !mini}<KeyHint key="Enter" />{/if}
      {#if prompts.countingDown}
        <svg class="skip-countdown" style:--duration="{SKIP_PROMPT_MS}ms" viewBox="0 0 20 20" aria-hidden="true">
          <circle cx="10" cy="10" r="8" />
          <circle cx="10" cy="10" r="8" pathLength="100" />
        </svg>
      {/if}
    </Button>
  </div>
{/if}
