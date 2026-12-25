import { cubicIn, cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import type { TransitionConfig } from "svelte/transition";
import { recommendationDeck } from "./recommendationDeck.svelte";

// recommendations turn like cards in a carousel, towards the side they are leaving to

interface TurnOptions {
  /** place among the lines of text, which follow each other */
  order?: number;
}

const FLIP_AWAY_MS = 220;
const LINE_DELAY_MS = 45;
export const BACKDROP_TURN_MS = 800;

/** the old poster turns away on its edge, then the new one completes the flip */
export function flipPoster(_node: Element, _options: TurnOptions, { direction }: { direction: string }) {
  const leaving = direction === "out";
  const angle = (leaving ? -90 : 90) * recommendationDeck.direction;
  return turn({
    delay: leaving ? 0 : FLIP_AWAY_MS,
    duration: leaving ? FLIP_AWAY_MS : 560,
    easing: leaving ? cubicIn : cubicOut,
    css: (_t, u) => `transform: rotateY(${u * angle}deg) scale(${1 - u * 0.08})`,
  });
}

export function swingLine(_node: Element, { order = 0 }: TurnOptions = {}) {
  const side = recommendationDeck.direction;
  return turn({
    delay: FLIP_AWAY_MS * 0.7 + order * LINE_DELAY_MS,
    duration: 520,
    easing: cubicOut,
    css: (t, u) => `opacity: ${t}; transform: translateX(${u * side * 72}px) rotateY(${u * side * 28}deg)`,
  });
}

export function swingAway(_node: Element) {
  const side = -recommendationDeck.direction;
  return turn({
    duration: FLIP_AWAY_MS,
    easing: cubicIn,
    css: (t, u) => `opacity: ${t}; transform: translateX(${u * side * 56}px) rotateY(${u * side * 20}deg)`,
  });
}

/** scaled up as far as it turns, so its edges never come into view */
export function turnBackdrop(_node: Element) {
  const side = recommendationDeck.direction;
  return turn({
    duration: BACKDROP_TURN_MS,
    easing: cubicOut,
    css: (_t, u) => `transform: translateX(${u * side * 5}%) rotateY(${u * side * 14}deg) scale(${1 + u * 0.22})`,
  });
}

function turn(config: TransitionConfig): TransitionConfig {
  if (!prefersReducedMotion.current) return config;
  return { ...config, delay: 0, css: (t) => `opacity: ${t}` };
}
