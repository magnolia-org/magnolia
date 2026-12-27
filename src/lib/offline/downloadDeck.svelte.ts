import { HeroDeck, type HeroPick } from "../home/heroDeck.svelte";
import { countLabel, type OfflineTitle } from "./library.svelte";

/** the downloaded titles at the top of the home page while offline */
class DownloadDeck extends HeroDeck {
  /** call whenever something may have been downloaded, deleted or watched */
  update(titles: OfflineTitle[]) {
    const picks = titles.filter(({ media }) => media.backdrop_path).map(toPick);
    const isKnown = ({ key, reason }: HeroPick) =>
      this.picks.some((pick) => pick.key === key && pick.reason === reason);
    // keeps the order that the user went through so far
    if (picks.length === this.picks.length && picks.every(isKnown)) return;
    this.picks = picks;
    this.show(Math.max(0, picks.findIndex(({ key }) => key === this.shown?.key)));
  }
}

function toPick(title: OfflineTitle): HeroPick {
  const { key, media, mediaType } = title;
  return {
    key,
    item: { ...media, genre_ids: media.genres?.map(({ id }) => id) ?? media.genre_ids },
    reason: mediaType === "movie" ? "Downloaded" : `${countLabel(title)} downloaded`,
  };
}

export const downloadDeck = new DownloadDeck();
