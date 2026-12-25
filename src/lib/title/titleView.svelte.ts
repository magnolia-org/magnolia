import type { MediaItem, MediaType } from "../types/tmdb";
import { TitleState } from "./titleState.svelte";

export type TitleTab = "seasons" | "cast" | "details";

/** a title page's data and where the user is on it, so going back finds it as it was */
export class TitleView {
  readonly title: TitleState;
  /** undefined until the user picks one */
  tab = $state<TitleTab>();
  /** undefined until the user picks one, null once they closed it */
  season = $state<number | null>();
  scrollTop = 0;

  constructor(media: MediaItem, mediaType: MediaType) {
    this.title = new TitleState(media, mediaType);
  }
}
