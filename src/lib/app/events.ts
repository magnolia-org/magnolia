import type { BrowsePage } from "../types/navigation";
import type { WatchProgressEntry } from "../types/backend";
import type { PlayerRequest } from "../types/player";
import type { MediaItem } from "../types/tmdb";

export interface OpenTitleDetail extends MediaItem {
  autoPlay?: boolean;
  resumeProgress?: WatchProgressEntry | null;
}

/** window events that let any component navigate without knowing the app around it */
interface AppEvents {
  openMediaDetail: OpenTitleDetail;
  openVideoPlayer: PlayerRequest;
  viewAll: BrowsePage;
}

export function emitAppEvent<Name extends keyof AppEvents>(name: Name, detail: AppEvents[Name]) {
  window.dispatchEvent(new CustomEvent(name, { detail }));
}

/** returns a function that stops listening */
export function onAppEvent<Name extends keyof AppEvents>(name: Name, handler: (detail: AppEvents[Name]) => void) {
  const listener = (event: Event) => handler((event as CustomEvent<AppEvents[Name]>).detail);
  window.addEventListener(name, listener);
  return () => window.removeEventListener(name, listener);
}
