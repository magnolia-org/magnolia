import { getCorsImageUrl, getImageUrl } from "../api/tmdb";
import type { MediaItem } from "../types/tmdb";
import { extractGroundColor } from "../utils/colorUtils";
import { preloadImage } from "../utils/preloadImage";
import { drawPicks, pickSeeds, recommendFrom, recommendTrending, type Recommendation } from "./recommendations";

const DECK_SIZE = 10;
const DEFAULT_GROUND_COLOR = "#1a1a1a";
// the lists fill in one after another at startup, so wait for them to settle
const SETTLE_MS = 300;
// a slow image doesn't hold up the next recommendation for longer than this
const MAX_ART_WAIT_MS = 1500;

export interface ShownRecommendation extends Recommendation {
  groundColor: string;
}

/** the recommendations at the top of the home page, one shown at a time */
class RecommendationDeck {
  loading = $state(true);
  shown = $state.raw<ShownRecommendation | null>(null);
  /** which way the last step went, so the page can turn along */
  direction: 1 | -1 = 1;
  #picks = $state.raw<Recommendation[]>([]);
  #index = $state(0);
  /** where the steps so far lead to, ahead of `#index` while artwork loads */
  #target = 0;
  #pool: Recommendation[] = [];
  #isPersonal = false;
  #seedKeys: string | null = null;
  #settleTimer: ReturnType<typeof setTimeout> | undefined;
  /** the latest request to show something. older ones are dropped */
  #request = 0;

  readonly next = $derived.by(() => this.#pickAt(this.#index + 1));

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

  step(by: 1 | -1) {
    return this.#show(this.#target + by, by);
  }

  shuffle() {
    this.#picks = drawPicks(this.#pool, DECK_SIZE);
    return this.#show(0);
  }

  async #fill(personal: Recommendation[]) {
    try {
      this.#isPersonal = personal.length > 0;
      this.#pool = this.#isPersonal ? personal : await recommendTrending();
      if (this.#isPersonal) {
        await this.shuffle();
      } else {
        this.#picks = this.#pool.slice(0, DECK_SIZE);
        await this.#show(0);
      }
    } catch (error) {
      console.error("failed to load trending titles:", error);
      // look again the next time the home page opens
      this.#seedKeys = null;
    } finally {
      this.loading = false;
    }
  }

  async #show(index: number, direction: 1 | -1 = 1) {
    const request = ++this.#request;
    const pick = this.#pickAt(index);
    if (!pick) return;
    this.#target = this.#picks.indexOf(pick);
    const groundColor = await prepareArt(pick.item);
    if (request !== this.#request) return;
    this.#index = this.#target;
    this.direction = direction;
    const isShown = this.shown?.key === pick.key && this.shown.reason === pick.reason;
    if (!isShown) this.shown = { ...pick, groundColor };
    // whichever way it goes next, the artwork is there
    for (const by of [1, -1]) {
      const neighbor = this.#pickAt(index + by);
      if (neighbor) loadArt(neighbor.item);
    }
  }

  #pickAt(index: number): Recommendation | undefined {
    const count = this.#picks.length;
    return this.#picks[(index + count) % count];
  }
}

interface Art {
  color: Promise<string | null>;
  loaded: Promise<unknown>;
}

/** kept, so going through the deck quickly doesn't wait for the same artwork again */
const artwork = new Map<string, Art>();

function loadArt({ backdrop_path, poster_path }: MediaItem): Art {
  const id = `${backdrop_path} ${poster_path}`;
  const known = artwork.get(id);
  if (known) return known;
  const color = extractGroundColor(getCorsImageUrl(backdrop_path, "w300")!).catch(() => {
    // try again the next time
    artwork.delete(id);
    return null;
  });
  const images = [getImageUrl(backdrop_path, "w1280"), getImageUrl(poster_path, "w500")].filter((url) => url !== null);
  const art = { color, loaded: Promise.all([color, ...images.map(preloadImage)]) };
  artwork.set(id, art);
  return art;
}

/** loads the artwork ahead of showing it, and resolves to the color that goes with it */
async function prepareArt(item: MediaItem): Promise<string> {
  const { color, loaded } = loadArt(item);
  const timeout = new Promise<null>((resolve) => setTimeout(resolve, MAX_ART_WAIT_MS, null));
  await Promise.race([loaded, timeout]);
  return (await Promise.race([color, timeout])) ?? DEFAULT_GROUND_COLOR;
}

export const recommendationDeck = new RecommendationDeck();
