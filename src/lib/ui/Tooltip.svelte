<script lang="ts">
  import { fade } from "svelte/transition";
  import "../../styles/ui/tooltip.css";

  /** shows every element's `title` in the app's own style, instead of the system's tooltip */

  const OPEN_DELAY_MS = 450;
  // moving on to the next button soon after shows its tooltip right away
  const WARM_MS = 300;
  const FADE_MS = 100;
  const GAP = 8;
  const WINDOW_MARGIN = 8;
  // the middle of a wider element can be far away from the pointer
  const MAX_CENTERED_WIDTH = 160;

  let text = $state("");
  let visible = $state(false);
  let popup = $state<HTMLElement>();

  let anchor: HTMLElement | null = null;
  let isFromFocus = false;
  let hasDescription = false;
  let pointerX = 0;
  let openTimer: ReturnType<typeof setTimeout> | undefined;
  let closedAt = -Infinity;

  const isSupported = "showPopover" in HTMLElement.prototype;
  // the title can change under the pointer, such as when play turns into pause
  const titleObserver = new MutationObserver(takeTitle);

  /** an empty title keeps the system from showing its own. screen readers get a description instead */
  function takeTitle() {
    const title = anchor?.getAttribute("title");
    if (!anchor || title === "") return;
    text = title ?? "";
    if (hasDescription) anchor.removeAttribute("aria-description");
    hasDescription = text !== "" && text !== anchor.getAttribute("aria-label");
    if (hasDescription) anchor.setAttribute("aria-description", text);
    if (title) anchor.setAttribute("title", "");
    else hide();
  }

  function enter(element: HTMLElement, fromFocus: boolean) {
    leave();
    anchor = element;
    isFromFocus = fromFocus;
    takeTitle();
    titleObserver.observe(element, { attributeFilter: ["title"] });
    if (!text) return;
    const isWarm = performance.now() - closedAt < WARM_MS;
    openTimer = setTimeout(() => (visible = true), isWarm ? 0 : OPEN_DELAY_MS);
  }

  function leave() {
    if (!anchor) return;
    hide();
    // changes that weren't reported yet
    if (titleObserver.takeRecords().length > 0) takeTitle();
    titleObserver.disconnect();
    if (text && anchor.getAttribute("title") === "") anchor.setAttribute("title", text);
    if (hasDescription) anchor.removeAttribute("aria-description");
    hasDescription = false;
    anchor = null;
    text = "";
  }

  function hide() {
    clearTimeout(openTimer);
    if (visible) closedAt = performance.now();
    visible = false;
  }

  function handlePointerOver(event: PointerEvent) {
    if (!isSupported || event.pointerType === "touch" || !(event.target instanceof Element)) return;
    // the tooltip itself can be hovered too, to read it when it is magnified
    if (popup?.contains(event.target)) return;
    pointerX = event.clientX;
    const element = event.target.closest<HTMLElement>("[title]");
    if (element === anchor) return;
    if (element) enter(element, false);
    else if (!isFromFocus || !anchor?.isConnected) leave();
  }

  function handlePointerOut(event: PointerEvent) {
    // out of the window
    if (!event.relatedTarget && !isFromFocus) leave();
  }

  function handlePointerMove(event: PointerEvent) {
    if (!visible) pointerX = event.clientX;
  }

  function handleFocusIn({ target }: FocusEvent) {
    if (!isSupported || !(target instanceof HTMLElement) || target === anchor) return;
    if (target.matches("[title]:focus-visible")) enter(target, true);
  }

  function handleFocusOut({ target }: FocusEvent) {
    if (isFromFocus && target === anchor) leave();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (!visible) return;
    if (event.key === "Escape") {
      // closes only the tooltip, not also the page or dialog under it
      event.preventDefault();
      event.stopPropagation();
      hide();
    } else if (event.key === "Enter" || event.key === " ") {
      hide();
    }
  }

  function handleScroll({ target }: Event) {
    if (!anchor || !(target instanceof Node) || !target.contains(anchor)) return;
    // focusing something can scroll it into view
    if (isFromFocus) place();
    else hide();
  }

  function place() {
    if (!popup || !anchor) return;
    const around = anchor.getBoundingClientRect();
    const { offsetWidth: width, offsetHeight: height } = popup;
    const followsPointer = !isFromFocus && around.width > MAX_CENTERED_WIDTH;
    const middle = followsPointer ? pointerX : around.left + around.width / 2;
    const furthestLeft = window.innerWidth - width - WINDOW_MARGIN;
    const above = around.top - height - GAP;
    popup.style.left = `${Math.round(Math.max(WINDOW_MARGIN, Math.min(middle - width / 2, furthestLeft)))}px`;
    popup.style.top = `${Math.round(above >= WINDOW_MARGIN ? above : around.bottom + GAP)}px`;
  }

  $effect(() => {
    if (!popup || !text) return;
    // everything outside of an open dialog ignores the pointer
    const dialog = anchor?.closest("dialog");
    if (dialog && popup.parentNode !== dialog) dialog.append(popup);
    // in the top layer, as dialogs are too
    if (!popup.matches(":popover-open")) popup.showPopover();
    place();
  });

  $effect(() => leave);
</script>

<svelte:document
  onpointerover={handlePointerOver}
  onpointerout={handlePointerOut}
  onpointermove={handlePointerMove}
  onpointerdowncapture={hide}
  onfocusin={handleFocusIn}
  onfocusout={handleFocusOut}
  onkeydowncapture={handleKeydown}
  onscrollcapture={handleScroll}
/>

<!-- screen readers get the same from the element's label or description -->
{#if visible}
  <div class="tooltip" popover="manual" aria-hidden="true" bind:this={popup} in:fade={{ duration: FADE_MS }}>{text}</div>
{/if}
