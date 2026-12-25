const HIDE_AFTER_MS = 2000;

/** the controls leave when the pointer rests, unless something still needs them */
export class ControlsVisibility {
  #recentlyMoved = $state(true);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #neededNow: () => boolean;

  readonly visible = $derived.by(() => this.#recentlyMoved || this.#neededNow());

  constructor(neededNow: () => boolean) {
    this.#neededNow = neededNow;
  }

  show() {
    this.#recentlyMoved = true;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => (this.#recentlyMoved = false), HIDE_AFTER_MS);
  }

  hide() {
    clearTimeout(this.#timer);
    this.#recentlyMoved = false;
  }
}
