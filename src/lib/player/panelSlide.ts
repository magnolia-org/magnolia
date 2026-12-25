import { cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import { fly } from "svelte/transition";

/** player panels rise from the controls and sink back into them */
export function panelSlide(node: Element) {
  return fly(node, { y: prefersReducedMotion.current ? 0 : 28, duration: 220, easing: cubicOut });
}
