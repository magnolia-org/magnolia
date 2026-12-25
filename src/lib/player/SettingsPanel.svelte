<script lang="ts">
  import { settings } from "../stores/settingsStore.svelte";
  import SegmentedControl from "../ui/SegmentedControl.svelte";
  import type { Player } from "./player.svelte";
  import PlayerPanel from "./PlayerPanel.svelte";
  import { SCALING_LEVELS, scalingHint, toScalingLevel } from "./videoScaling";
  import "../../styles/ui/menu.css";
  import "../../styles/ui/switch.css";
  import "../../styles/player/settings-panel.css";

  let { player }: { player: Player } = $props();

  const { video } = $derived(player);
  const SPEEDS = [0.5, 0.75, 1, 1.25, 1.5, 2].map((speed) => ({ id: speed, label: String(speed) }));
  const scaling = $derived(toScalingLevel(settings.values.video_scaling));
  const stereo = $derived(settings.values.force_stereo_audio);
  const markers = $derived(!settings.values.hide_chapter_markers);
</script>

{#snippet toggle(icon: string, label: string, checked: boolean, onchange: (checked: boolean) => void)}
  <button type="button" class="menu-row" role="switch" aria-checked={checked} onclick={() => onchange(!checked)}>
    <i class={icon} aria-hidden="true"></i>
    <span>{label}</span>
    <span class="ui-switch"></span>
  </button>
{/snippet}

<PlayerPanel {player} label="Settings" width="348px">
  <div class="player-panel-list player-settings">
    <div class="player-setting">
      <p><i class="ri-speed-line" aria-hidden="true"></i>Speed</p>
      <SegmentedControl label="Speed" options={SPEEDS} bind:value={() => video.speed, (speed) => video.setSpeed(speed)} />
    </div>
    {#if player.scalingMode}
      <div class="player-setting">
        <p>
          <i class="ri-aspect-ratio-line" aria-hidden="true"></i>Scaling
          <small>{scalingHint(player.scalingMode, scaling)}</small>
        </p>
        <SegmentedControl
          label="Scaling"
          options={SCALING_LEVELS}
          bind:value={() => scaling, (video_scaling) => settings.update({ video_scaling })}
        />
      </div>
    {/if}
    <hr class="menu-divider" />
    <div class="player-toggles">
      {@render toggle("ri-headphone-line", "Force stereo", stereo, (force_stereo_audio) =>
        settings.update({ force_stereo_audio }))}
      {@render toggle("ri-bookmark-line", "Chapter markers", markers, (shown) =>
        settings.update({ hide_chapter_markers: !shown }))}
    </div>
    <hr class="menu-divider" />
    <div class="player-toggles">
      {#if !player.playsFromDisk}
        <button type="button" class="menu-row" onclick={() => (player.panel = "statistics")}>
          <i class="ri-line-chart-line" aria-hidden="true"></i>
          <span>Statistics</span>
          <i class="ri-arrow-right-s-line" aria-hidden="true"></i>
        </button>
      {/if}
      <button type="button" class="menu-row" onclick={() => player.openExternally()}>
        <i class="ri-external-link-line" aria-hidden="true"></i>
        <span>Open in external player</span>
      </button>
    </div>
  </div>
</PlayerPanel>
