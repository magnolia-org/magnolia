<script lang="ts" module>
  export interface PlayFace {
    label: string;
    detail?: string;
    icon?: string;
    /** how much was watched already, from 0 to 1 */
    progress?: number;
  }
</script>

<script lang="ts">
  import { loadingLabel } from "../player/loadingLabel";
  import type { LoadingStage, PlaybackLoading } from "../types/player";
  import KeyHint from "./KeyHint.svelte";
  import "../../styles/ui/play-button.css";

  interface Props {
    face: PlayFace;
    /** turns the button into the loading indicator, where a click stops loading */
    loading?: PlaybackLoading | null;
    disabled?: boolean;
    onclick: () => void;
  }

  let { face, loading = null, disabled = false, onclick }: Props = $props();

  const ARC_LENGTH: Record<LoadingStage, number> = { peers: 18, buffering: 42, starting: 78, error: 18 };
  const RESIZE_MS = 450;

  const text = $derived(loading ? loadingLabel(loading) : face);

  let button: HTMLButtonElement;
  let widthBefore = 0;
  let resize: Animation | undefined;

  $effect.pre(() => {
    void text.label;
    widthBefore = button?.offsetWidth ?? 0;
  });

  // css can't animate a width that follows the text, so glide from the old one to the new one
  $effect(() => {
    void text.label;
    resize?.cancel();
    const width = button.offsetWidth;
    const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!widthBefore || widthBefore === width || reducedMotion) return;
    resize = button.animate(
      [widthBefore, width].map((value) => ({ width: `${value}px`, overflow: "clip" })),
      { duration: RESIZE_MS, easing: "cubic-bezier(0.32, 0.72, 0, 1)" },
    );
  });
</script>

<button
  type="button"
  class={["play-button", { loading }]}
  title={loading ? "Stop loading" : undefined}
  bind:this={button}
  {disabled}
  {onclick}
>
  <span class="play-button-disc" style:--play-progress="{(face.progress ?? 0) * 100}%">
    <i class={face.icon ?? "ri-play-fill"} aria-hidden="true"></i>
    <svg class="play-button-spinner" viewBox="0 0 42 42" aria-hidden="true">
      <circle cx="21" cy="21" r="21" fill="#1a181c" />
      <circle cx="21" cy="21" r="16" fill="none" stroke="rgba(255, 255, 255, 0.2)" stroke-width="3" />
      <g>
        <circle
          class="play-button-arc"
          style:--arc={ARC_LENGTH[loading?.stage ?? "peers"]}
          cx="21"
          cy="21"
          r="16"
          fill="none"
          stroke="#fff"
          stroke-width="3"
          stroke-linecap="round"
        />
      </g>
      <rect class="play-button-stop" x="15.5" y="15.5" width="11" height="11" rx="2.5" fill="#fff" />
    </svg>
  </span>
  {#key text.label}
    <span class="play-button-label">
      {text.label}
      {#if text.detail}<small>{text.detail}</small>{/if}
    </span>
  {/key}
  {#if loading}<KeyHint key="Esc" />{/if}
</button>
