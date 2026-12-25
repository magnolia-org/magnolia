import { tick } from "svelte";
import { TitleView } from "../title/titleView.svelte";
import type { BrowsePage, OpenPage, OpenTitle, TitleIntent } from "../types/navigation";
import type { MediaItem } from "../types/tmdb";
import { mediaTypeOf } from "../utils/media";
import type { OpenTitleDetail } from "./events";

/** the title pages and lists opened on top of home, as a history to go back and forward in */
class Navigation {
  #pages = $state.raw<OpenPage[]>([]);
  /** -1 is home */
  #index = $state(-1);
  /** home and lists share this one, title pages scroll by themselves and lie on top of it */
  scroller = $state.raw<HTMLElement | null>(null);
  #scrollOfHome = 0;
  #scrollOfLists = new WeakMap<BrowsePage, number>();

  /** every list up to the current page. they stay loaded, and the last one is on top */
  readonly browsePages = $derived(
    this.#pages.slice(0, this.#index + 1).flatMap((open) => (open.kind === "browse" ? [open.page] : [])),
  );

  get title(): OpenTitle | null {
    const current = this.#pages[this.#index];
    return current?.kind === "title" ? current : null;
  }

  openTitle(media: MediaItem, intent: TitleIntent | null = null) {
    const mediaType = mediaTypeOf(media);
    const current = this.title;
    if (current?.media.id === media.id && current.media.media_type === mediaType) {
      this.#replaceTitle({ ...current, intent });
      return;
    }
    const view = new TitleView(media, mediaType);
    this.#open({ kind: "title", media: { ...media, media_type: mediaType }, intent, view });
  }

  /** hands out the open title's intent once, so coming back to the page doesn't repeat it */
  takeIntent(): TitleIntent | null {
    const current = this.title;
    if (!current?.intent) return null;
    this.#replaceTitle({ ...current, intent: null });
    return current.intent;
  }

  openFromEvent({ autoPlay, resumeProgress, ...media }: OpenTitleDetail) {
    this.openTitle(media, autoPlay ? { kind: "play", progress: resumeProgress ?? null } : null);
  }

  openBrowsePage(page: BrowsePage) {
    this.#open({ kind: "browse", page });
  }

  back() {
    if (this.#index >= 0) this.#goTo(this.#index - 1);
  }

  forward() {
    if (this.#index < this.#pages.length - 1) this.#goTo(this.#index + 1);
  }

  #open(page: OpenPage) {
    this.#pages = [...this.#pages.slice(0, this.#index + 1), page];
    this.#goTo(this.#index + 1);
  }

  #replaceTitle(title: OpenTitle) {
    this.#pages = this.#pages.with(this.#index, title);
  }

  async #goTo(index: number) {
    this.#saveScroll();
    this.#index = index;
    await tick();
    const list = this.browsePages.at(-1);
    this.scroller?.scrollTo({ top: list ? (this.#scrollOfLists.get(list) ?? 0) : this.#scrollOfHome });
  }

  #saveScroll() {
    const top = this.scroller?.scrollTop ?? 0;
    const list = this.browsePages.at(-1);
    if (list) this.#scrollOfLists.set(list, top);
    else this.#scrollOfHome = top;
  }
}

export const navigation = new Navigation();
