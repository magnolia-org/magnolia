<script lang="ts">
  import { tick } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import "../../styles/ui/clamped-text.css";

  /** shows the first lines of a text, with a button for the rest when there is more */
  let { text, lines = 4 }: { text: string; lines?: number } = $props();

  const RESIZE_MS = 280;

  let expanded = $state(false);
  /** stays off while the text closes, so its last lines remain visible until they are covered */
  let clamped = $state(true);
  let overflows = $state(false);

  let paragraph: HTMLElement;
  let resizing: Animation | undefined;

  async function toggle() {
    const from = paragraph.offsetHeight;
    resizing?.cancel();
    expanded = !expanded;
    clamped = !expanded;
    await tick();
    const to = paragraph.offsetHeight;
    clamped = false;

    const duration = prefersReducedMotion.current ? 0 : RESIZE_MS;
    resizing = paragraph.animate(
      { height: [`${from}px`, `${to}px`] },
      { duration, easing: "cubic-bezier(0.3, 0, 0.1, 1)" },
    );
    resizing.onfinish = () => (clamped = !expanded);
  }

  function trackOverflow(paragraph: HTMLElement) {
    const observer = new ResizeObserver(() => {
      // the whole text always fits, which says nothing about the clamped one
      if (clamped) overflows = paragraph.scrollHeight > paragraph.clientHeight + 1;
    });
    observer.observe(paragraph);
    return () => observer.disconnect();
  }
</script>

<div class="clamped-text">
  <p class={{ clamped }} style:--lines={lines} bind:this={paragraph} {@attach trackOverflow}>{text}</p>
  {#if overflows}
    <button type="button" aria-expanded={expanded} onclick={toggle}>
      {expanded ? "Less" : "More"}
    </button>
  {/if}
</div>
