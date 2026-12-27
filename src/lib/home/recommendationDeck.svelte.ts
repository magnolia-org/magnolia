import type { MediaItem } from "../types/tmdb";
import { HeroDeck } from "./heroDeck.svelte";
import { drawPicks, pickSeeds, recommendFrom, recommendTrending, type Recommendation } from "./recommendations";

const DECK_SIZE = 10;
// the lists fill in one after another at startup, so wait for them to settle
const SETTLE_MS = 300;

/** the recommendations at the top of the home page */
class RecommendationDeck extends HeroDeck<Recommendation> {
  loading = $state(true);
  #pool: Recommendation[] = [];
  #isPersonal = false;
  #seedKeys: string | null = null;
  #settleTimer: ReturnType<typeof setTimeout> | undefined;

  /** call whenever the user's lists change */
  update(myList: MediaItem[], history: MediaItem[]) {
    const seeds = pickSeeds(myList, history);
    const seedKeys = seeds.map(({ key }) => key).join();
    if (seedKeys === this.#seedKeys) return;
    this.#seedKeys = seedKeys;
    // personal picks stay, so adding the shown one to my list doesn't replace it
    if (this.#isPersonal) return;
    clearTimeout(this.#settleTimer);
    this.#settleTimer = setTimeout(async () => {
      const picks = await recommendFrom(seeds, [...myList, ...history]);
      if (seedKeys === this.#seedKeys) await this.#fill(picks);
    }, SETTLE_MS);
  }

  override shuffle() {
    this.picks = drawPicks(this.#pool, DECK_SIZE);
    return this.show(0);
  }

  async #fill(personal: Recommendation[]) {
    try {
      this.#isPersonal = personal.length > 0;
      this.#pool = this.#isPersonal ? personal : await recommendTrending();
      if (this.#isPersonal) {
        await this.shuffle();
      } else {
        this.picks = this.#pool.slice(0, DECK_SIZE);
        await this.show(0);
      }
    } catch (error) {
      console.error("failed to load trending titles:", error);
      // look again the next time the home page opens
      this.#seedKeys = null;
    } finally {
      this.loading = false;
    }
  }
}

export const recommendationDeck = new RecommendationDeck();
