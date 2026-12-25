<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "../ui/Button.svelte";
  import { panelSlide } from "./panelSlide";
  import type { Player } from "./player.svelte";
  import "../../styles/player/player-panel.css";

  interface Props {
    player: Player;
    label: string;
    width: string;
    /** opened from another panel, so it gets a heading with a way back */
    nested?: boolean;
    /** buttons at the end of the heading */
    actions?: Snippet;
    children: Snippet;
  }

  let { player, label, width, nested = false, actions, children }: Props = $props();

  // the mini player has no room beside a panel, so there it takes the whole window
  const hasHeading = $derived(nested || player.window.mini);
</script>

<section class="player-panel" aria-label={label} style:--panel-width={width} transition:panelSlide>
  {#if hasHeading}
    <header>
      <Button kind="bare" size="small" icon="ri-arrow-left-s-line" label="Back" onclick={() => player.leavePanel()} />
      <h3>{label}</h3>
      {@render actions?.()}
    </header>
  {/if}
  <div class="player-panel-body">{@render children()}</div>
</section>
