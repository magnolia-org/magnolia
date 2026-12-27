import { setOffline } from "../api/backend";
import { downloads } from "../downloads/downloadStore.svelte";
import { settings } from "../stores/settingsStore.svelte";
import { connection } from "./connection.svelte";
import { useSavedImages } from "./savedImages";
import { saveMissingTitles } from "./saveTitles";

// interrupted downloads give up after a minute or so, unless they are told that it's the connection
const STALL_CHECK_MS = 20_000;

/** follows the connection, and keeps what is needed to do without it */
export function startOfflineSupport() {
  useSavedImages();
  connection.watch();
  $effect.root(() => {
    $effect(() => {
      void connection.offline;
      settings.loaded
        // it may have changed again by then
        .then(() => setOffline(connection.offline))
        .then(saveMissingTitles)
        .catch((error) => console.error("failed to follow the connection:", error));
    });
  });
  setInterval(() => {
    const active = downloads.running.filter((download) => download.active);
    if (active.length > 0 && active.every(({ speed }) => speed === 0)) connection.check();
  }, STALL_CHECK_MS);
}
