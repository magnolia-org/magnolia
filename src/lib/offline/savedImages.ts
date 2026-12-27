import { convertFileSrc } from "@tauri-apps/api/core";
import { connection } from "./connection.svelte";

const TMDB_IMAGES = "https://image.tmdb.org/t/p/";
// the backend answers these with the images of downloaded titles
const SAVED_IMAGES = convertFileSrc("", "saved-image");

/** the address of an image that was saved with a download. `path` is its path on tmdb */
export function savedImageUrl(path: string, size: string): string {
  return `${SAVED_IMAGES}${size}${path}`;
}

/** the image each element failed to load, so one that is nowhere isn't looked for forever */
const failed = new WeakMap<HTMLImageElement, string>();

/** has images come from the disk when tmdb fails, and the other way around */
export function useSavedImages() {
  // errors of images don't bubble, but they can be captured on their way down
  window.addEventListener("error", ({ target }) => target instanceof HTMLImageElement && replaceFailed(target), {
    capture: true,
  });
}

function replaceFailed(image: HTMLImageElement) {
  const isSaved = image.src.startsWith(SAVED_IMAGES);
  if (!isSaved && !image.src.startsWith(TMDB_IMAGES)) return;
  const file = image.src.slice((isSaved ? SAVED_IMAGES : TMDB_IMAGES).length);
  if (failed.get(image) === file) return;
  failed.set(image, file);
  // the webview may still have it in its cache
  if (!isSaved) image.src = SAVED_IMAGES + file;
  else if (!connection.chosen) image.src = TMDB_IMAGES + file;
}
