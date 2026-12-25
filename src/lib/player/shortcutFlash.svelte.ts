const VISIBLE_MS = 700;

export interface Flash {
  /** the same kind twice in a row updates the message in place */
  kind: string;
  /** an icon class, or the shape playback just changed to */
  icon: string | { shape: "play" | "pause" };
  /** empty to show just the icon */
  text: string;
  side: "left" | "center" | "right";
  /** where the icon moves on every press */
  nudge: "left" | "right" | "up" | "down" | null;
}

type FlashOptions = Partial<Pick<Flash, "kind" | "side" | "nudge">>;

/** the short message that confirms a key press */
export class ShortcutFlash {
  current = $state.raw<Flash | null>(null);
  /** counts the key presses, so each one nudges the icon again */
  presses = $state(0);
  #seconds = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  show(icon: string, text: string, { kind = icon, ...options }: FlashOptions = {}) {
    this.#present({ side: "center", nudge: null, ...options, kind, icon, text });
  }

  showPlayback(playing: boolean) {
    this.#present({ kind: "playback", icon: { shape: playing ? "play" : "pause" }, text: "", side: "center", nudge: null });
  }

  /** adds up while the key is pressed again and again */
  showSeek(seconds: number) {
    const kind = seconds < 0 ? "back" : "forward";
    this.#seconds = this.current?.kind === kind ? this.#seconds + seconds : seconds;
    const text = `${this.#seconds > 0 ? "+" : ""}${this.#seconds}s`;
    if (seconds < 0) this.show("ri-rewind-fill", text, { kind, side: "left", nudge: "left" });
    else this.show("ri-speed-fill", text, { kind, side: "right", nudge: "right" });
  }

  #present(flash: Flash) {
    this.current = flash;
    this.presses += 1;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => (this.current = null), VISIBLE_MS);
  }
}
