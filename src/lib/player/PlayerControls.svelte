<script lang="ts">
  import Button from "../ui/Button.svelte";
  import PlayPauseIcon from "../ui/PlayPauseIcon.svelte";
  import { formatTime } from "../utils/format";
  import type { PanelId, Player } from "./player.svelte";
  import SeekBar from "./SeekBar.svelte";
  import { volume } from "./volume.svelte";
  import VolumeSlider from "./VolumeSlider.svelte";
  import "../../styles/player/player-controls.css";

  let { player }: { player: Player } = $props();

  const { video, guide } = $derived(player);
  const mini = $derived(player.window.mini);
</script>

{#snippet panelButton(panel: PanelId, icon: string, label: string)}
  {const open = $derived(player.panel === panel)}
  <Button kind="bare" {icon} {label} aria-expanded={open} onclick={() => player.togglePanel(panel)} />
{/snippet}

{#snippet playIcon()}
  <PlayPauseIcon shape={video.playing ? "pause" : "play"} />
{/snippet}

<div class="player-controls">
  <SeekBar {player} />
  <div class="player-buttons">
    <span class="player-play">
      <Button
        kind="bare"
        icon={playIcon}
        label={video.playing ? "Pause" : "Play"}
        onclick={() => video.togglePause()}
      />
    </span>
    {#if !mini}<VolumeSlider />{/if}
    <time>{formatTime(video.time)} <span>/ {formatTime(video.duration)}</span></time>

    {#if mini}
      <Button
        kind="bare"
        icon={volume.icon}
        label={volume.muted ? "Unmute" : "Mute"}
        onclick={() => volume.toggleMute()}
      />
    {/if}
    {@render panelButton("tracks", "ri-closed-captioning-line", "Audio and subtitles")}
    {#if !mini && guide.seasonNumbers.length > 0}{@render panelButton("episodes", "ri-film-line", "Episodes")}{/if}
    {#if !mini && video.chapters.length > 0}{@render panelButton("chapters", "ri-list-check", "Chapters")}{/if}
    {@render panelButton("settings", "ri-settings-3-line", "Settings")}
    {#if mini}
      <Button
        kind="bare"
        icon={player.window.pinned ? "ri-pushpin-fill" : "ri-pushpin-line"}
        label="Keep on top"
        aria-pressed={player.window.pinned}
        onclick={() => player.window.togglePinned()}
      />
      <Button
        kind="bare"
        icon="ri-picture-in-picture-exit-line"
        label="Back to full window"
        onclick={() => player.window.leaveMini()}
      />
    {:else}
      <Button kind="bare" icon="ri-picture-in-picture-line" label="Mini player" onclick={() => player.window.toggleMini()} />
      <Button
        kind="bare"
        icon={player.window.fullscreen ? "ri-fullscreen-exit-line" : "ri-fullscreen-line"}
        label={player.window.fullscreen ? "Leave fullscreen" : "Fullscreen"}
        onclick={() => player.window.toggleFullscreen()}
      />
    {/if}
  </div>
</div>
