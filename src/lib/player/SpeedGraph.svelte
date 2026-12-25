<script lang="ts">
  import { formatSpeed } from "../utils/format";
  import { SPEED_HISTORY, type SpeedSample } from "./streamMonitor.svelte";
  import "../../styles/player/speed-graph.css";

  /** one entry per second, oldest first */
  let { samples }: { samples: SpeedSample[] } = $props();

  const WIDTH = 320;
  const HEIGHT = 96;
  const TOP_MARGIN = 16;
  const STEP = WIDTH / (SPEED_HISTORY - 1);

  /** counted from the newest sample */
  let hoveredAge = $state<number | null>(null);

  const top = $derived(roundTop(Math.max(0, ...samples.map(({ down, up }) => Math.max(down, up)))));
  const shown = $derived((hoveredAge === null ? null : samples.at(-1 - hoveredAge)) ?? samples.at(-1) ?? { down: 0, up: 0 });
  const downLine = $derived(line(({ down }) => down));
  const upLine = $derived(line(({ up }) => up));

  /** a round number above the fastest sample, so the scale doesn't jump every second */
  function roundTop(speed: number): number {
    const magnitude = 2 ** Math.floor(Math.log2(Math.max(speed, 250_000)));
    return [1, 1.5, 2].map((factor) => factor * magnitude).find((value) => value >= speed) ?? speed;
  }

  function xOf(index: number): number {
    return WIDTH - (samples.length - 1 - index) * STEP;
  }

  function yOf(speed: number): number {
    return HEIGHT - (speed / top) * (HEIGHT - TOP_MARGIN);
  }

  function line(speedOf: (sample: SpeedSample) => number): string {
    return samples.map((sample, i) => `${i ? "L" : "M"}${xOf(i).toFixed(1)},${yOf(speedOf(sample)).toFixed(1)}`).join(" ");
  }

  function hover(event: PointerEvent & { currentTarget: SVGElement }) {
    const { right, width } = event.currentTarget.getBoundingClientRect();
    const age = Math.round(((right - event.clientX) / width) * (SPEED_HISTORY - 1));
    hoveredAge = age >= 0 && age < samples.length ? age : null;
  }
</script>

<div class="speed-graph">
  <div class="speed-graph-values">
    <div><small>Download</small><strong>{formatSpeed(shown.down)}</strong></div>
    <div class="up"><small>Upload</small><strong>{formatSpeed(shown.up)}</strong></div>
    <span>Top {formatSpeed(top)}</span>
  </div>
  <svg
    viewBox="0 0 {WIDTH} {HEIGHT}"
    preserveAspectRatio="none"
    role="img"
    aria-label="Download and upload speed over the last two minutes"
    onpointermove={hover}
    onpointerleave={() => (hoveredAge = null)}
  >
    {#if samples.length > 1}
      <path class="area" d="{downLine} L{WIDTH},{HEIGHT} L{xOf(0)},{HEIGHT} Z" />
      <path class="up" d={upLine} />
      <path class="down" d={downLine} />
    {/if}
    <path class="base" d="M0,{HEIGHT - 0.5} L{WIDTH},{HEIGHT - 0.5}" />
    {#if hoveredAge !== null}
      {const x = $derived(WIDTH - hoveredAge * STEP)}
      <path class="base" d="M{x},{TOP_MARGIN} L{x},{HEIGHT}" />
    {/if}
  </svg>
  <div class="speed-graph-times"><span>2 min ago</span><span>{hoveredAge ? `${hoveredAge}s ago` : "Now"}</span></div>
</div>
