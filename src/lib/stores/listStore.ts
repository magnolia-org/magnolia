import { writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import type { MediaItem } from "../types/tmdb";
import { migrateFromLocalStorage } from "./localStorageMigration";

function createListStore() {
  const { subscribe, set } = writable<MediaItem[]>([]);

  async function init() {
    await migrateFromLocalStorage("myList", async (items) => {
      if (Array.isArray(items) && items.length > 0) await invoke("set_my_list", { items });
    });
    try {
      set((await invoke<MediaItem[] | null>("get_my_list")) ?? []);
    } catch (error) {
      console.error("failed to load my list:", error);
    }
  }

  init();

  return {
    subscribe,

    async toggleItem(item: MediaItem) {
      try {
        set(await invoke<MediaItem[]>("toggle_my_list_item", { item }));
      } catch (error) {
        console.error("failed to toggle my list item:", error);
      }
    },
  };
}

export const myListStore = createListStore();
