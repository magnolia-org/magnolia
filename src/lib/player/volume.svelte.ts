import { setMpvOption } from "./mpv";

/** kept outside the player, so the next episode is as loud as this one */
class Volume {
  /** from 0 to 1 */
  level = $state(1);
  muted = $state(false);

  readonly silent = $derived(this.muted || this.level === 0);
  readonly icon = $derived(
    this.silent ? "ri-volume-mute-fill" : this.level < 0.5 ? "ri-volume-down-fill" : "ri-volume-up-fill",
  );

  /** sends the current values to mpv, which starts at full volume */
  apply() {
    setMpvOption("volume", Math.round(this.level * 100));
    setMpvOption("mute", this.muted ? "yes" : "no");
  }

  set(level: number) {
    this.level = Math.min(1, Math.max(0, Math.round(level * 100) / 100));
    if (this.level > 0) this.muted = false;
    this.apply();
  }

  toggleMute() {
    this.muted = !this.muted;
    this.apply();
  }
}

export const volume = new Volume();
