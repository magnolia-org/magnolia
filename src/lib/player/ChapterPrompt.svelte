<script lang="ts">
  import { fade } from "svelte/transition";
  import Button from "../ui/Button.svelte";
  import Countdown from "../ui/Countdown.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import { SKIP_PROMPT_MS } from "./chapterPrompts.svelte";
  import NextEpisodeCard from "./NextEpisodeCard.svelte";
  import type { Player } from "./player.svelte";
  import "../../styles/player/chapter-prompt.css";

  let { player }: { player: Player } = $props();

  const { prompts } = $derived(player);
  const mini = $derived(player.window.mini);
  const next = $derived(prompts.nextEpisode);
  const size = $derived(mini ? "small" : "medium");
</script>

{#if next && player.promptVisible && !prompts.cardClosed && !mini}
  <NextEpisodeCard {player} {next} />
{:else if player.promptVisible && (next || prompts.skippable)}
  <div class="player-prompt player-prompt-buttons" transition:fade={{ duration: 180 }}>
    {#if prompts.skippable}
      <Button kind="solid" {size} onclick={() => prompts.skip()}>
        Skip {prompts.skippable.title}
        {#if !mini && !next}<KeyHint key="Enter" />{/if}
        {#if prompts.countingDown && !next}<Countdown duration={SKIP_PROMPT_MS} />{/if}
      </Button>
    {/if}
    {#if next}
      <Button kind="solid" {size} icon="ri-skip-forward-line" onclick={() => player.playNext()}>
        Next episode
        {#if !mini}<KeyHint key="Enter" />{/if}
      </Button>
    {/if}
  </div>
{/if}
