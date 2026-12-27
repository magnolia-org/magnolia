import type { MediaItem } from "../types/tmdb";
import { loadArt, prepareArt } from "./heroArt";
import { turn } from "./turnTransition";

/** a title that can be at the top of the home page */
export interface HeroPick {
  key: string;
  item: MediaItem;
  /** why it is there, like "Because you watched Arcane" */
  reason: string;
}

export type ShownPick<Pick extends HeroPick = HeroPick> = Pick & { groundColor: string };

/** titles for the top of the home page, one shown at a time */
export class HeroDeck<Pick extends HeroPick = HeroPick> {
  shown = $state.raw<ShownPick<Pick> | null>(null);
  protected picks = $state.raw<Pick[]>([]);
  #index = $state(0);
  /** where the steps so far lead to, ahead of `#index` while artwork loads */
  #target = 0;
  /** the latest request to show something. older ones are dropped */
  #request = 0;

  readonly next = $derived.by(() => this.#pickAt(this.#index + 1));

  step(by: 1 | -1) {
    return this.show(this.#target + by, by);
  }

  shuffle() {
    this.picks = this.picks.toSorted(() => Math.random() - 0.5);
    return this.show(0);
  }

  protected async show(index: number, direction: 1 | -1 = 1) {
    const request = ++this.#request;
    const pick = this.#pickAt(index);
    if (!pick) {
      this.shown = null;
      return;
    }
    this.#target = this.picks.indexOf(pick);
    const groundColor = await prepareArt(pick.item);
    if (request !== this.#request) return;
    this.#index = this.#target;
    turn.direction = direction;
    const isShown = this.shown?.key === pick.key && this.shown.reason === pick.reason;
    if (!isShown) this.shown = { ...pick, groundColor };
    // whichever way it goes next, the artwork is there
    for (const by of [1, -1]) {
      const neighbor = this.#pickAt(index + by);
      if (neighbor) loadArt(neighbor.item);
    }
  }

  #pickAt(index: number): Pick | undefined {
    const count = this.picks.length;
    return this.picks[(index + count) % count];
  }
}
