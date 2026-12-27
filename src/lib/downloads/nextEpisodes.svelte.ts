import { get } from "svelte/store";
import { forgetNextEpisodes } from "../api/backend";
import { connection } from "../offline/connection.svelte";
import { settings } from "../stores/settingsStore.svelte";
import { watchProgressStore } from "../stores/watchProgressStore";
import { hasAired, type ListedEpisode } from "../title/episodes";
import type { EpisodeTarget } from "../title/playTarget";
import { TitleState } from "../title/titleState.svelte";
import type { Download } from "../types/downloads";
import { episodeKey } from "../utils/episodeKeys";
import { downloads } from "./downloadStore.svelte";
import { requestDownload } from "./requestDownload";

/** downloads the episodes after each one that was watched, for as long as the app runs */
export function keepNextEpisodes() {
  const tried = new Set<string>();
  let wasOffline = connection.offline;
  let working = Promise.resolve();
  $effect.root(() => {
    $effect(() => {
      const watched = downloads.all.filter(({ next_wanted }) => next_wanted);
      const ids = new Set(watched.map(({ id }) => id));
      // what failed is tried again with another connection, and what was taken care of can be watched again
      const connectionChanged = connection.offline !== wasOffline;
      wasOffline = connection.offline;
      for (const id of tried) if (connectionChanged || !ids.has(id)) tried.delete(id);
      for (const download of watched.filter(({ id }) => !tried.has(id))) {
        tried.add(download.id);
        // one after another, since two of the same show want the same episodes
        working = working
          .then(() => downloadAfter(download))
          .catch((error) => console.error(`failed to download what comes after ${download.id}:`, error));
      }
    });
  });
}

async function downloadAfter({ id, media, media_id, season, episode }: Download) {
  await Promise.all([settings.loaded, watchProgressStore.loaded]);
  const title = new TitleState({ ...media, id: media_id }, "tv");
  await title.load();
  // without all seasons it would skip some
  if (title.failed || title.seasonNumbers.some((number) => !title.seasons[number])) {
    throw new Error("the episodes didn't load");
  }
  const episodes = [...title.episodesBySeason.values()].flat();
  const targets = episodesAfter(episodes, { season, episode })
    .filter(({ season, episode }) => !isWatched(media_id, season, episode))
    .slice(0, settings.values.keep_next_episodes);
  const isNew = (target: EpisodeTarget) => !downloads.find(media_id, "tv", target.season, target.episode);
  const wanted = targets.filter(isNew);
  if (wanted.length > 0) await requestDownload(title, wanted, { listMissing: true });
  await forgetNextEpisodes([id]);
}

/** those that are out */
function episodesAfter(episodes: ListedEpisode[], last: EpisodeTarget): EpisodeTarget[] {
  return episodes
    .filter(({ season, number }) => season > last.season || (season === last.season && number > last.episode))
    .filter(({ episode }) => hasAired(episode))
    .map(({ season, number }) => ({ season, episode: number }));
}

function isWatched(showId: number, season: number, episode: number): boolean {
  return Boolean(get(watchProgressStore)[episodeKey(showId, season, episode)]?.watched);
}
