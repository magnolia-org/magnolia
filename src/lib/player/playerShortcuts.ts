import { runTopEscapeHandler } from "../utils/escapeStack";
import type { Player } from "./player.svelte";
import type { ShortcutFlash } from "./shortcutFlash.svelte";
import { volume } from "./volume.svelte";

export function formatOffset(seconds: number): string {
  // "|| 0" takes the minus from -0
  const rounded = Math.round(seconds * 10) / 10 || 0;
  return `${rounded > 0 ? "+" : ""}${rounded.toFixed(1)}s`;
}

type Shortcut = (player: Player, flash: ShortcutFlash) => void;

function seekBy(seconds: number): Shortcut {
  return ({ video }, flash) => {
    video.seek(video.time + seconds);
    flash.showSeek(seconds);
  };
}

function changeVolume(amount: number): Shortcut {
  return (_, flash) => {
    volume.set(volume.level + amount);
    flash.show(volume.icon, `${Math.round(volume.level * 100)}%`, {
      kind: "volume",
      nudge: amount > 0 ? "up" : "down",
    });
  };
}

function shiftSubtitles(seconds: number): Shortcut {
  return ({ tracks }, flash) => {
    tracks.shiftOffset(seconds);
    flash.show("ri-closed-captioning-line", formatOffset(tracks.offset), { kind: "offset" });
  };
}

const togglePause: Shortcut = ({ video }, flash) => {
  video.togglePause();
  flash.showPlayback(video.playing);
};

const SHORTCUTS: Record<string, Shortcut> = {
  " ": togglePause,
  k: togglePause,
  arrowleft: seekBy(-5),
  arrowright: seekBy(5),
  j: seekBy(-10),
  l: seekBy(10),
  arrowup: changeVolume(0.1),
  arrowdown: changeVolume(-0.1),
  u: changeVolume(-0.2),
  m: (_, flash) => {
    volume.toggleMute();
    flash.show(volume.icon, volume.muted ? "Muted" : "Unmuted");
  },
  f: ({ window }, flash) => {
    flash.show("ri-fullscreen-line", window.fullscreen ? "Leaving fullscreen" : "Fullscreen");
    window.toggleFullscreen();
  },
  p: ({ window }) => window.toggleMini(),
  t: ({ window }) => window.mini && window.togglePinned(),
  a: shiftSubtitles(-0.1),
  d: shiftSubtitles(0.1),
};

/** keys that make sense to hold down */
const REPEATABLE = new Set(["arrowleft", "arrowright", "j", "l", "arrowup", "arrowdown", "u", "a", "d"]);

export function handlePlayerKey(event: KeyboardEvent, player: Player, flash: ShortcutFlash) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.target instanceof HTMLInputElement) return;
  const key = event.key.toLowerCase();

  if (key === "escape") {
    event.preventDefault();
    if (!runTopEscapeHandler() && player.window.fullscreen) player.window.toggleFullscreen();
    return;
  }
  // a button reached with the keyboard keeps the keys that press it
  const onFocusedButton = event.target instanceof HTMLElement && event.target.matches("button:focus-visible");
  if (onFocusedButton && (key === " " || key === "enter")) return;

  if (key === "enter") {
    if (player.panel || event.repeat) return;
    // a prompt that left must not act on a key pressed for something else
    if (!player.promptVisible) return;
    if (player.prompts.nextEpisode) player.playNext();
    else if (player.prompts.skippable) player.prompts.skip();
    return;
  }
  const shortcut = SHORTCUTS[key];
  if (!shortcut || player.external.active) return;
  event.preventDefault();
  if (!event.repeat || REPEATABLE.has(key)) shortcut(player, flash);
}
