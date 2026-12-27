<script lang="ts">
  import { fly } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { getImageUrl } from "../api/tmdb";
  import type { ListedEpisode } from "../title/episodes";
  import Button from "../ui/Button.svelte";
  import Countdown from "../ui/Countdown.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import { formatMinutes } from "../utils/format";
  import { episodeCode } from "../utils/media";
  import { NEXT_EPISODE_MS } from "./chapterPrompts.svelte";
  import type { Player } from "./player.svelte";
  import "../../styles/player/next-episode-card.css";

  /** shows when the outro starts, leaves by itself unless the pointer rests on it, and comes back with the controls */
  let { player, next }: { player: Player; next: ListedEpisode } = $props();

  const { prompts, guide } = $derived(player);
  const art = $derived(next.episode.still_path || guide.show?.backdrop_path);
  const about = $derived(
    [`Next, ${episodeCode(next.season, next.numberLabel)}`, next.episode.runtime && formatMinutes(next.episode.runtime)]
      .filter(Boolean)
      .join(", "),
  );

  // leaving the screen doesn't count as the pointer leaving
  $effect(() => () => (prompts.held = false));
</script>

<section
  class="player-prompt next-episode"
  aria-label="Next episode"
  onpointerenter={() => (prompts.held = true)}
  onpointerleave={() => (prompts.held = false)}
  transition:fly={{ y: prefersReducedMotion.current ? 0 : 12, duration: 220 }}
>
  {#if art}<img src={getImageUrl(art, "w780")} alt="" />{/if}
  <button type="button" class="next-episode-close" aria-label="Hide" title="Hide" onclick={() => prompts.closeCard()}>
    {#if prompts.countingDown && !prompts.held}<Countdown duration={NEXT_EPISODE_MS} />{/if}
    <i class="ri-close-line" aria-hidden="true"></i>
  </button>
  <p>{about}</p>
  <h3 title={next.name}>{next.name}</h3>
  <div class="next-episode-actions">
    <Button icon="ri-play-fill" onclick={() => player.playNext()}>Play <KeyHint key="Enter" /></Button>
    {#if prompts.skippable}<Button onclick={() => prompts.skip()}>Skip {prompts.skippable.title}</Button>{/if}
  </div>
</section>
