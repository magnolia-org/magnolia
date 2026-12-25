<script lang="ts">
  import type { Snippet } from "svelte";
  import { pushEscapeHandler } from "../utils/escapeStack";
  import "../../styles/ui/popover.css";

  interface Props {
    /** which edge of the trigger the popup lines up with */
    align?: "start" | "end";
    open?: boolean;
    width?: string;
    role?: "menu" | "listbox" | "dialog";
    trigger: Snippet<[{ open: boolean; toggle: () => void }]>;
    children: Snippet<[{ close: () => void }]>;
  }

  let { align = "start", open = $bindable(false), width = "216px", role = "menu", trigger, children }: Props = $props();

  // keeps the popup clear of the window's edge
  const WINDOW_MARGIN = 20;

  let upwards = $state(false);
  let root: HTMLElement;
  let popup: HTMLElement;

  $effect(() => {
    if (open) return pushEscapeHandler(close);
  });

  function toggle() {
    upwards = root.getBoundingClientRect().bottom + popup.offsetHeight + WINDOW_MARGIN > window.innerHeight;
    open = !open;
  }

  function close() {
    open = false;
  }

  function closeFromOutside(event: Event) {
    // a row that removed itself on click is no longer inside, but it wasn't outside either
    const target = event.target as Node;
    if (target.isConnected && !root.contains(target)) close();
  }
</script>

<svelte:window onclick={closeFromOutside} onfocusin={closeFromOutside} />

<div class={["popover", align, { open, upwards }]} bind:this={root}>
  {@render trigger({ open, toggle })}
  <div class="popover-popup" {role} style:width bind:this={popup}>{@render children({ close })}</div>
</div>
