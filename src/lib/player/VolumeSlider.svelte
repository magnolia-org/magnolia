<script lang="ts">
  import Button from "../ui/Button.svelte";
  import { volume } from "./volume.svelte";
  import "../../styles/player/volume-slider.css";

  let track: HTMLElement;
  let dragging = $state(false);

  const level = $derived(volume.muted ? 0 : volume.level);

  function follow(event: PointerEvent) {
    const { bottom, height } = track.getBoundingClientRect();
    volume.set((bottom - event.clientY) / height);
  }

  function start(event: PointerEvent & { currentTarget: HTMLElement }) {
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging = true;
    follow(event);
  }
</script>

<div class={["volume", { dragging }]}>
  <div
    class="volume-slider"
    role="slider"
    aria-label="Volume"
    aria-orientation="vertical"
    aria-valuemin={0}
    aria-valuemax={100}
    aria-valuenow={Math.round(level * 100)}
    tabindex="0"
    style:--level={level}
    onpointerdown={start}
    onpointermove={(event) => dragging && follow(event)}
    onpointerup={() => (dragging = false)}
    onpointercancel={() => (dragging = false)}
  >
    <span bind:this={track}></span>
  </div>
  <Button kind="bare" icon={volume.icon} label={volume.muted ? "Unmute" : "Mute"} onclick={() => volume.toggleMute()} />
</div>
