<script lang="ts">
  import { settings } from "../stores/settingsStore.svelte";
  import { formatTime } from "../utils/format";
  import type { Player } from "./player.svelte";
  import { mergeSpans, seekSegments, spanGradient, toSpans } from "./seekBar";
  import "../../styles/player/seek-bar.css";

  let { player }: { player: Player } = $props();

  const { video, stream } = $derived(player);
  const AVAILABLE_COLOR = "rgba(255, 255, 255, 0.24)";

  let bar: HTMLElement;
  /** the pointer's place on the bar, from 0 to 1 */
  let pointer = $state<number | null>(null);

  const segments = $derived(
    seekSegments(settings.values.hide_chapter_markers ? [] : video.chapters, video.duration),
  );
  const availableSpans = $derived(
    player.playsFromDisk ? [] : mergeSpans([...stream.downloaded, ...toSpans(video.cached, video.duration)]),
  );
  const played = $derived(
    player.scrubbing && pointer !== null ? pointer : video.duration ? Math.min(1, video.time / video.duration) : 0,
  );
  const pointedSegment = $derived(
    pointer === null ? undefined : segments.find(({ end }) => pointer! < end) ?? segments.at(-1),
  );

  function follow(event: PointerEvent) {
    const { left, width } = bar.getBoundingClientRect();
    pointer = Math.min(1, Math.max(0, (event.clientX - left) / width));
  }

  function startScrubbing(event: PointerEvent) {
    if (event.button !== 0 || !video.duration) return;
    bar.setPointerCapture(event.pointerId);
    follow(event);
    player.scrubbing = true;
  }

  function stopScrubbing() {
    if (!player.scrubbing) return;
    if (pointer !== null) video.seek(pointer * video.duration);
    player.scrubbing = false;
    if (!bar.matches(":hover")) pointer = null;
  }
</script>

<div
  class={["seek-bar", { scrubbing: player.scrubbing }]}
  role="slider"
  aria-label="Position"
  aria-valuemin={0}
  aria-valuemax={Math.round(video.duration)}
  aria-valuenow={Math.round(video.time)}
  aria-valuetext={formatTime(video.time)}
  tabindex="0"
  style:--played="{played * 100}%"
  style:--available={spanGradient(availableSpans, AVAILABLE_COLOR)}
  bind:this={bar}
  onpointerdown={startScrubbing}
  onpointermove={follow}
  onpointerup={stopScrubbing}
  onpointercancel={() => (player.scrubbing = false)}
  onpointerleave={() => !player.scrubbing && (pointer = null)}
>
  <!-- every segment is a window onto one bar behind them all, so the colors run through the gaps -->
  {#each segments as segment (segment.start)}
    {const width = $derived(segment.end - segment.start)}
    <span
      class={["seek-segment", { last: segment.end === 1, pointed: segments.length > 1 && segment === pointedSegment }]}
      style:left="{segment.start * 100}%"
      style:width="{width * 100}%"
    >
      <span style:left="{(-segment.start / width) * 100}%" style:width="{100 / width}%"></span>
    </span>
  {/each}
  <span class="seek-thumb"></span>

  {#if pointer !== null && video.duration}
    <div class="seek-tooltip" style:--at="{pointer * 100}%">
      {formatTime(pointer * video.duration)}
      {#if pointedSegment?.title}<span>{pointedSegment.title}</span>{/if}
    </div>
  {/if}
</div>
