<script lang="ts">
  import "../../styles/ui/scrollbar.css";

  /** draws over the scroller's content instead of taking a strip of its width */
  let { scroller }: { scroller: HTMLElement | undefined } = $props();

  const MIN_THUMB_HEIGHT = 44;
  // how much of the view a click next to the thumb scrolls by
  const PAGE_STEP = 0.9;

  let trackHeight = $state(0);
  let viewHeight = $state(0);
  let contentHeight = $state(0);
  let scrollTop = $state(0);
  let grabbedAt = $state<{ pointerY: number; scrollTop: number } | null>(null);

  const maxScroll = $derived(contentHeight - viewHeight);
  const thumbHeight = $derived(Math.max(MIN_THUMB_HEIGHT, (trackHeight * viewHeight) / contentHeight));
  const thumbTravel = $derived(trackHeight - thumbHeight);

  $effect(() => {
    if (!scroller) return;
    const element = scroller;

    function measure() {
      viewHeight = element.clientHeight;
      contentHeight = element.scrollHeight;
      scrollTop = element.scrollTop;
    }

    const observer = new ResizeObserver(measure);
    function observeAll() {
      observer.disconnect();
      for (const target of [element, ...element.children]) observer.observe(target);
      // removing the last child changes no other size
      measure();
    }
    observeAll();
    const childObserver = new MutationObserver(observeAll);
    childObserver.observe(element, { childList: true });
    element.addEventListener("scroll", measure, { passive: true });
    return () => {
      observer.disconnect();
      childObserver.disconnect();
      element.removeEventListener("scroll", measure);
    };
  });

  function grab(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    event.currentTarget.setPointerCapture(event.pointerId);
    grabbedAt = { pointerY: event.clientY, scrollTop };
  }

  function drag(event: PointerEvent) {
    if (!grabbedAt || !scroller) return;
    const moved = event.clientY - grabbedAt.pointerY;
    scroller.scrollTop = grabbedAt.scrollTop + (moved / thumbTravel) * maxScroll;
  }

  function scrollOnePage(event: PointerEvent & { currentTarget: HTMLElement }) {
    const thumbTop = (scrollTop / maxScroll) * thumbTravel;
    const clicked = event.clientY - event.currentTarget.getBoundingClientRect().top;
    scroller?.scrollBy({ top: Math.sign(clicked - thumbTop) * viewHeight * PAGE_STEP, behavior: "smooth" });
  }
</script>

<!-- only for the pointer, the scroller itself already handles the keyboard -->
<div
  class={["scrollbar", { needless: maxScroll < 1 }]}
  aria-hidden="true"
  bind:clientHeight={trackHeight}
  onpointerdown={scrollOnePage}
>
  <div
    class={["scrollbar-thumb", { grabbed: grabbedAt }]}
    role="presentation"
    style:height="{thumbHeight}px"
    style:transform="translateY({maxScroll > 0 ? (scrollTop / maxScroll) * thumbTravel : 0}px)"
    onpointerdown={grab}
    onpointermove={drag}
    onlostpointercapture={() => (grabbedAt = null)}
  ></div>
</div>
