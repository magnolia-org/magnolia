import { writable } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { HistoryItem } from "../types/backend";
import type { MediaType } from "../types/tmdb";

// the tiles read camel case, the backend sends snake case
function toHistoryItem(item: HistoryItem): HistoryItem {
  return {
    ...item,
    watchedAt: item.watched_at,
    currentSeason: item.current_season,
    currentEpisode: item.current_episode,
    currentTimestamp: item.current_timestamp,
    number_of_seasons: item.number_of_seasons ?? null,
    last_season_number: item.last_season_number ?? null,
    last_season_episode_count: item.last_season_episode_count ?? null,
    finished: Boolean(item.finished),
  };
}

// the backend adds titles while it records progress and returns them sorted for display
function createWatchHistoryStore() {
  const { subscribe, set } = writable<HistoryItem[]>([]);

  async function reload() {
    try {
      const history = await invoke<HistoryItem[] | null>("get_watch_history");
      set((history ?? []).map(toHistoryItem));
    } catch (error) {
      console.error("failed to load watch history:", error);
      set([]);
    }
  }

  reload();
  listen("watch-state-changed", reload).catch((error) => {
    console.error("failed to listen for watch state changes:", error);
  });

  return {
    subscribe,

    async removeItem(mediaId: number, mediaType: MediaType) {
      try {
        await invoke("remove_watch_history_item", { mediaId, mediaType });
      } catch (error) {
        console.error("failed to remove watch history item:", error);
      }
    },

    async clear() {
      try {
        await invoke("clear_watch_history");
      } catch (error) {
        console.error("failed to clear watch history:", error);
      }
    },
  };
}

export const watchHistoryStore = createWatchHistoryStore();
