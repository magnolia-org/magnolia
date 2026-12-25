import { getSavedArtwork } from "../api/backend";

const TMDB_IMAGES = "https://image.tmdb.org/";

/** has images of downloaded titles come from the disk when tmdb can't be reached */
export function useSavedArtwork() {
  // errors of images don't bubble, but they can be captured on their way down
  window.addEventListener("error", (event) => replaceFailedImage(event.target), { capture: true });
}

async function replaceFailedImage(image: EventTarget | null) {
  if (!(image instanceof HTMLImageElement) || !image.src.startsWith(TMDB_IMAGES)) return;
  const failed = image.src;
  const file = failed.split("?")[0]!.split("/").at(-1)!;
  const saved = await getSavedArtwork(file).catch(() => null);
  // it may show something else by now
  if (saved && image.src === failed) image.src = saved;
}
