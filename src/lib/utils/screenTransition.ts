import { prefersReducedMotion } from "svelte/motion";
import { fade } from "svelte/transition";

/** softens the cut between full screens. `.content-scroll` in app.css waits as long before it hides */
export function screenFade(node: Element) {
  return fade(node, { duration: prefersReducedMotion.current ? 0 : 160 });
}
