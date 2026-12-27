import { untrack } from "svelte";
import { settings } from "../stores/settingsStore.svelte";

// any answer will do. a single one of these being down or blocked doesn't mean there is no internet
const PROBES = ["https://api.themoviedb.org/3/", "https://magnoliatmdb.wyziemagnolia.workers.dev/"];
const PROBE_TIMEOUT_MS = 5000;
// a computer that just woke up needs a moment to connect
const SECOND_LOOK_MS = 2000;
const LOOK_AGAIN_MS = 10_000;

/** whether there is internet, and whether the user wants to use it */
class Connection {
  /** the last look found no connection */
  lost = $state(false);
  checking = $state(false);
  /** the user turned offline mode on */
  readonly chosen = $derived(settings.values.offline_mode);
  readonly offline = $derived(this.chosen || this.lost);

  #running: Promise<void> | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;

  /** follows the connection from here on. call it once */
  watch() {
    window.addEventListener("online", () => this.check());
    window.addEventListener("offline", () => this.check());
    $effect.root(() => {
      $effect(() => {
        if (!this.chosen) untrack(() => this.check());
      });
    });
  }

  /** looks whether the internet can be reached */
  check(): Promise<void> {
    this.#running ??= this.#look().finally(() => (this.#running = null));
    return this.#running;
  }

  /** calls `handler` whenever things can be loaded again. returns a function that stops it */
  onReturn(handler: () => void): () => void {
    let wasOffline = this.offline;
    return $effect.root(() => {
      $effect(() => {
        const { offline } = this;
        if (wasOffline && !offline) untrack(handler);
        wasOffline = offline;
      });
    });
  }

  async #look() {
    await settings.loaded;
    if (this.chosen) return;
    clearTimeout(this.#timer);
    this.checking = true;
    let found = await findInternet();
    if (!found && !this.lost && navigator.onLine) {
      await new Promise((resolve) => setTimeout(resolve, SECOND_LOOK_MS));
      found = await findInternet();
    }
    this.checking = false;
    this.lost = !found;
    if (this.lost) this.#timer = setTimeout(() => this.check(), LOOK_AGAIN_MS);
  }
}

function findInternet(): Promise<boolean> {
  const signal = AbortSignal.timeout(PROBE_TIMEOUT_MS);
  const probes = PROBES.map((url) => fetch(url, { method: "HEAD", mode: "no-cors", cache: "no-store", signal }));
  return Promise.any(probes).then(
    () => true,
    () => false,
  );
}

export const connection = new Connection();
