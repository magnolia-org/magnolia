import { invoke } from "@tauri-apps/api/core";
import { migrateFromLocalStorage } from "./localStorageMigration";

// tracker extension ids to search, empty for auto. saved in the backend settings

const migration = migrateFromLocalStorage("trackerPreference", async (trackers) => {
  if (Array.isArray(trackers) && trackers.length > 0) await invoke("set_tracker_preference", { trackers });
});

export async function getTrackerPreference(): Promise<string[]> {
  await migration;
  try {
    return await invoke<string[]>("get_tracker_preference");
  } catch (error) {
    console.error("failed to load tracker preference:", error);
    return [];
  }
}

export async function setTrackerPreference(trackers: string[]) {
  try {
    await invoke("set_tracker_preference", { trackers: Array.isArray(trackers) ? trackers : [] });
  } catch (error) {
    console.error("failed to save tracker preference:", error);
  }
}
