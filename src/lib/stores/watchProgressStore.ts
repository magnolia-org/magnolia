import { writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { WatchProgressMap, WatchProgressUpdate } from "../types/backend";
import { migrateFromLocalStorage } from "./localStorageMigration";

// a copy of the backend's progress map. the backend owns every rule, including what counts as watched
function createWatchProgressStore() {
  const { subscribe, set } = writable<WatchProgressMap>({});

  async function reload() {
    try {
      set((await invoke<WatchProgressMap | null>("get_watch_progress")) ?? {});
    } catch (error) {
      console.error("failed to load watch progress:", error);
      set({});
    }
  }

  async function init() {
    await migrateFromLocalStorage("watchProgress", async (progress) => {
      if (progress && typeof progress === "object" && Object.keys(progress).length > 0) {
        await invoke("set_watch_progress", { progress });
      }
    });
    await reload();
    listen("watch-state-changed", reload).catch((error) => {
      console.error("failed to listen for watch state changes:", error);
    });
  }

  const loaded = init();

  return {
    subscribe,
    /** resolves once the saved progress is there */
    loaded,

    async recordProgress(update: WatchProgressUpdate) {
      try {
        return await invoke("record_watch_progress", { update });
      } catch (error) {
        console.error("failed to record watch progress:", error);
        return null;
      }
    },
  };
}

export const watchProgressStore = createWatchProgressStore();
