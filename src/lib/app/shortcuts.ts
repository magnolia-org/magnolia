import { playback } from "../player/playbackSession.svelte";
import { runTopEscapeHandler } from "../utils/escapeStack";
import { navigation } from "./navigation.svelte";

const MOUSE_BACK = 3;
const MOUSE_FORWARD = 4;

function isTyping(event: KeyboardEvent): boolean {
  return event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement;
}

export function handleKeydown(event: KeyboardEvent) {
  // the player has its own keys
  if (playback.isWatching || isTyping(event)) return;

  if (event.key === "Escape") {
    event.preventDefault();
    if (!runTopEscapeHandler()) navigation.back();
    return;
  }
  const withModifier = event.altKey || event.metaKey;
  if (!withModifier || playback.loading) return;
  if (event.key === "ArrowLeft") navigation.back();
  else if (event.key === "ArrowRight") navigation.forward();
  else return;
  event.preventDefault();
}

export function handleMouseup(event: MouseEvent) {
  if (playback.player || playback.loading) return;
  if (event.button === MOUSE_BACK) navigation.back();
  else if (event.button === MOUSE_FORWARD) navigation.forward();
  else return;
  event.preventDefault();
}
