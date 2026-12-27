import type { EpisodeTarget } from "../title/playTarget";
import type { TitleView } from "../title/titleView.svelte";
import type { WatchProgressEntry } from "./backend";
import type { MediaItem, MediaType } from "./tmdb";

/** something the title page does by itself once it has loaded */
export type TitleIntent =
  | { kind: "play"; progress: WatchProgressEntry | null }
  | { kind: "changeSource"; season: number | null; episode: number | null }
  | { kind: "download"; episodes: EpisodeTarget[] };

export interface OpenTitle {
  kind: "title";
  media: MediaItem & { media_type: MediaType };
  intent: TitleIntent | null;
  view: TitleView;
}

/** the props of the view all page */
export interface BrowsePage {
  title: string;
  type?: string;
  category?: string | null;
  filterId?: number;
  customItems?: MediaItem[] | null;
}

export interface OpenBrowsePage {
  kind: "browse";
  page: BrowsePage;
}

export type OpenPage = OpenTitle | OpenBrowsePage;
