import { cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import { fade, scale } from "svelte/transition";

// every modal opens and closes with these two, so they all move alike
const TIMING = { duration: 400, easing: cubicOut };

export function modalBackdrop(node: Element) {
  return fade(node, TIMING);
}

/** the panel settles into place from slightly larger, and only the backdrop around it fades */
export function modalPanel(node: Element) {
  return scale(node, { ...TIMING, start: prefersReducedMotion.current ? 1 : 1.08, opacity: 1 });
}
