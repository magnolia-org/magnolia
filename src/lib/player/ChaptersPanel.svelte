<script lang="ts">
  import { formatTime } from "../utils/format";
  import type { Player } from "./player.svelte";
  import PlayerPanel from "./PlayerPanel.svelte";
  import "../../styles/ui/menu.css";

  let { player }: { player: Player } = $props();

  const { video } = $derived(player);

  function open(start: number) {
    video.seek(start);
    player.panel = null;
  }
</script>

<PlayerPanel {player} label="Chapters" width="280px">
  <div class="player-panel-list">
    {#each video.chapters as chapter (chapter.start)}
      {const playing = $derived(chapter === video.chapter)}
      <button type="button" class="menu-row" aria-current={playing} onclick={() => open(chapter.start)}>
        <time>{formatTime(chapter.start)}</time>
        <span>{chapter.title}</span>
        {#if playing}<small>Playing</small>{/if}
      </button>
    {/each}
  </div>
</PlayerPanel>
