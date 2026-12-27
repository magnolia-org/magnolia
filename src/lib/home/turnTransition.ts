import { cubicIn, cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import type { TransitionConfig } from "svelte/transition";

// the titles of the hero turn like cards in a carousel, towards the side they are leaving to

/** which way the last step went */
export const turn: { direction: 1 | -1 } = { direction: 1 };

interface TurnOptions {
  /** place among the lines of text, which follow each other */
  order?: number;
}

const FLIP_AWAY_MS = 220;
const LINE_DELAY_MS = 45;
const BACKDROP_TURN_MS = 800;
// a poster seen from its edge can't be told from none
const EDGE_ANGLE = 89;

/** when the side the cards turn away to is clear for the next one */
let clearAt = 0;

/** the old poster turns away on its edge, then the new one completes the flip */
export function flipPoster(node: Element, _options: TurnOptions, { direction }: { direction: string }) {
  const edge = 90 * turn.direction;
  if (direction === "out") return flipAway(node, -edge);
  return animate(node, {
    delay: timeUntilClear(),
    duration: 560,
    easing: cubicOut,
    css: (_t, u) => `transform: rotateY(${u * edge}deg) scale(${1 - u * 0.08})`,
  });
}

/** goes on from wherever the poster is, as it may still be turning in */
function flipAway(node: Element, edge: number): TransitionConfig {
  freeze(node);
  const { m11, m13 } = new DOMMatrix(getComputedStyle(node).transform);
  const angle = (Math.atan2(-m13, m11) * 180) / Math.PI;
  const scale = Math.hypot(m11, m13);
  if (Math.abs(angle) > EDGE_ANGLE) return { duration: 0 };
  return animate(node, {
    duration: leaveFor(Math.min(1, Math.abs(edge - angle) / 90)),
    easing: cubicIn,
    css: (t, u) => `transform: rotateY(${t * angle + u * edge}deg) scale(${t * scale + u * 0.92})`,
  });
}

export function swingLine(node: Element, { order = 0 }: TurnOptions = {}) {
  const side = turn.direction;
  return animate(node, {
    delay: timeUntilClear() * 0.7 + order * LINE_DELAY_MS,
    duration: 520,
    easing: cubicOut,
    css: (t, u) => `opacity: ${t}; transform: translateX(${u * side * 72}px) rotateY(${u * side * 28}deg)`,
  });
}

export function swingAway(node: Element) {
  // lines that haven't come in yet stay out
  freeze(node);
  const visible = Number(getComputedStyle(node.firstElementChild ?? node).opacity);
  const side = -turn.direction;
  return animate(node, {
    duration: leaveFor(visible),
    easing: cubicIn,
    css: (t, u) => `opacity: ${t}; transform: translateX(${u * side * 56}px) rotateY(${u * side * 20}deg)`,
  });
}

/** scaled up as far as it turns, so its edges never come into view */
export function turnBackdrop(node: Element) {
  const side = turn.direction;
  return animate(node, {
    duration: BACKDROP_TURN_MS,
    easing: cubicOut,
    css: (_t, u) => `transform: translateX(${u * side * 5}%) rotateY(${u * side * 14}deg) scale(${1 + u * 0.22})`,
  });
}

/** how long something takes to leave, given how much of it is there */
function leaveFor(share: number): number {
  const duration = FLIP_AWAY_MS * share;
  clearAt = Math.max(clearAt, performance.now() + duration);
  return duration;
}

function timeUntilClear(): number {
  return Math.max(0, clearAt - performance.now());
}

/** keeps everything in it as it looks now */
function freeze(node: Element) {
  for (const animation of node.getAnimations({ subtree: true })) animation.pause();
}

function animate(node: Element, config: TransitionConfig): TransitionConfig {
  if (!prefersReducedMotion.current) return config;
  const opacity = Number(getComputedStyle(node).opacity);
  return { ...config, delay: 0, css: (t) => `opacity: ${t * opacity}` };
}
