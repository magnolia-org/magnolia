<script lang="ts">
  import type { Snippet } from "svelte";
  import "../../styles/ui/scroller.css";

  /** a horizontal row with arrow buttons, whose edges fade out while there is more to scroll to */
  let { children }: { children: Snippet } = $props();

  // an arrow moves by most of the visible width, so the last tile stays in view
  const PAGE_STEP = 0.8;
  const EDGE_TOLERANCE = 10;

  let canScrollLeft = $state(false);
  let canScrollRight = $state(false);
  let track: HTMLElement;
  let content: HTMLElement;

  function updateEdges() {
    const end = track.scrollWidth - track.clientWidth;
    canScrollLeft = track.scrollLeft > EDGE_TOLERANCE;
    canScrollRight = track.scrollLeft < end - EDGE_TOLERANCE;
  }

  $effect(() => {
    const observer = new ResizeObserver(updateEdges);
    observer.observe(track);
    observer.observe(content);
    return () => observer.disconnect();
  });

  function scrollPage(direction: 1 | -1) {
    track.scrollBy({ left: direction * track.clientWidth * PAGE_STEP, behavior: "smooth" });
  }
</script>

<div class={["scroller", { "more-left": canScrollLeft, "more-right": canScrollRight }]}>
  <div class="scroller-track" bind:this={track} onscroll={updateEdges}>
    <div class="scroller-content" bind:this={content}>{@render children()}</div>
  </div>
  {#if canScrollLeft}
    <button type="button" class="scroller-arrow left" aria-label="Scroll left" tabindex="-1" onclick={() => scrollPage(-1)}>
      <i class="ri-arrow-left-s-line" aria-hidden="true"></i>
    </button>
  {/if}
  {#if canScrollRight}
    <button type="button" class="scroller-arrow right" aria-label="Scroll right" tabindex="-1" onclick={() => scrollPage(1)}>
      <i class="ri-arrow-right-s-line" aria-hidden="true"></i>
    </button>
  {/if}
</div>
