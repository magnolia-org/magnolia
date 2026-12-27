import { fromStore } from "svelte/store";
import { checkIsAnime, findEpisodeGroups, getEpisodeGroups, getResumeTarget, warmUpPlayback } from "../api/backend";
import {
  getCorsImageUrl,
  getMovieExternalIds,
  getTVExternalIds,
} from "../api/tmdb";
import { downloads } from "../downloads/downloadStore.svelte";
import { connection } from "../offline/connection.svelte";
import { loadSeason, loadTitleDetails } from "../offline/savedTitles";
import { nextDownload } from "../offline/nextDownload";
import { myListStore } from "../stores/listStore";
import { watchProgressStore } from "../stores/watchProgressStore";
import type { ResumeTarget, WatchProgressEntry } from "../types/backend";
import type { MediaDetails, MediaItem, MediaType } from "../types/tmdb";
import { extractGroundColor } from "../utils/colorUtils";
import { episodeKey, titleKey } from "../utils/episodeKeys";
import { episodeGroups, hasAired, listEpisodes, type EpisodeGroups, type ListedEpisode, type SeasonMap } from "./episodes";

const DEFAULT_GROUND_COLOR = "#1a1a1a";
const MIN_RECOMMENDATION_VOTES = 10;
const MAX_RECOMMENDATIONS = 20;

const progress = fromStore(watchProgressStore);
const myList = fromStore(myListStore);

/** everything the title page knows about one movie or show */
export class TitleState {
  readonly media: MediaItem;
  readonly mediaType: MediaType;

  details = $state.raw<MediaDetails | null>(null);
  failed = $state(false);
  /** true when tmdb likely knows more than what is shown */
  outdated = $state(false);
  groundColor = $state(DEFAULT_GROUND_COLOR);
  isAnime = $state(false);
  /** where play continues from, null when there is nothing to resume */
  resume = $state.raw<ResumeTarget | null>(null);
  seasons = $state.raw<SeasonMap>({});
  seasonsLoaded = $state(false);
  groups = $state.raw<EpisodeGroups>(new Map());

  readonly inMyList = $derived.by(() =>
    myList.current.some((item) => item.id === this.media.id && item.media_type === this.mediaType),
  );
  /** specials are left out */
  readonly seasonNumbers = $derived.by(() =>
    (this.details?.seasons ?? []).map((season) => season.season_number).filter((number) => number > 0),
  );
  readonly episodesBySeason = $derived.by(() => {
    const lists = this.seasonNumbers.map((season) => [season, listEpisodes(season, this.seasons, this.groups)] as const);
    return new Map<number, ListedEpisode[]>(lists);
  });
  readonly airedEpisodes = $derived.by(() =>
    [...this.episodesBySeason.values()].flat().filter(({ episode }) => hasAired(episode)),
  );
  /** the ones that can be played right now, which are only the downloaded ones while offline */
  readonly playableBySeason = $derived.by(() => {
    if (!connection.offline) return this.episodesBySeason;
    const playable = [...this.episodesBySeason]
      .map(([season, episodes]) => [season, episodes.filter((listed) => this.isDownloaded(listed))] as const)
      .filter(([, episodes]) => episodes.length > 0);
    return new Map(playable);
  });
  /** how many episodes are out, but can't be played without a connection */
  readonly unreachableCount = $derived.by(() => {
    return this.airedEpisodes.length - [...this.playableBySeason.values()].flat().length;
  });
  /** whether anything of it can be played */
  readonly playable = $derived.by(
    () => !connection.offline || nextDownload(this.media.id, this.mediaType) !== undefined,
  );
  /** a finished show counts as watched once its last episode is */
  readonly watched = $derived.by(() => {
    if (this.mediaType === "movie") return Boolean(this.titleProgress?.watched);
    const lastSeason = this.seasonNumbers.at(-1);
    const lastEpisode = lastSeason === undefined ? undefined : this.seasons[lastSeason]?.episodes.at(-1);
    return Boolean(lastEpisode && this.episodeProgress(lastSeason!, lastEpisode.episode_number)?.watched);
  });

  #externalId: Promise<string | null> | null = null;
  #warmedUp = "";

  constructor(media: MediaItem, mediaType: MediaType) {
    this.media = media;
    this.mediaType = mediaType;
  }

  get titleProgress(): WatchProgressEntry | undefined {
    return progress.current[titleKey(this.media.id, this.mediaType)];
  }

  episodeProgress(season: number, episode: number): WatchProgressEntry | undefined {
    return progress.current[episodeKey(this.media.id, season, episode)];
  }

  isDownloaded({ season, number }: ListedEpisode): boolean {
    return downloads.find(this.media.id, this.mediaType, season, number)?.state === "done";
  }

  async load() {
    this.failed = false;
    try {
      const { details, saved } = await loadTitleDetails(this.media.id, this.mediaType);
      this.details = details;
      this.outdated = saved;
      await Promise.all([this.#loadGroundColor(details), this.#loadSeasons(details), this.#detectAnime(details)]);
      if (this.isAnime && this.seasonNumbers.length > 0) await this.#loadAnimeNumbering();
    } catch (error) {
      console.error("failed to load the title:", error);
      this.failed = !this.details;
      this.outdated = true;
    }
  }

  async refreshResume() {
    if (!this.details) return;
    try {
      this.resume = await this.findResumeTarget();
      this.#warmUp();
    } catch (error) {
      console.error("failed to load the resume position:", error);
    }
  }

  /** `progress` replaces the saved position, like the next episode handed over by the player */
  findResumeTarget(progress: WatchProgressEntry | null = null): Promise<ResumeTarget | null> {
    return getResumeTarget(this.media.id, this.mediaType, this.details?.seasons ?? [], progress);
  }

  recommendations(): MediaItem[] {
    // they can't be opened then
    if (connection.offline) return [];
    const usable = (items: MediaItem[] = []) =>
      items.filter((item) => item.poster_path && (item.vote_count ?? 0) >= MIN_RECOMMENDATION_VOTES);
    const recommended = usable(this.details?.recommendations?.results);
    // similar titles are less on point, so they only fill in
    const picks = recommended.length > 0 ? recommended : usable(this.details?.similar?.results);
    return picks
      .slice(0, MAX_RECOMMENDATIONS)
      .map((item) => ({ ...item, media_type: item.media_type ?? this.mediaType }));
  }

  imdbId(): Promise<string | null> {
    const load = this.mediaType === "movie" ? getMovieExternalIds : getTVExternalIds;
    this.#externalId ??= load(this.media.id)
      .then((ids) => ids.imdb_id ?? null)
      .catch((error) => {
        console.warn("failed to get the imdb id:", error);
        this.#externalId = null;
        return null;
      });
    return this.#externalId;
  }

  toggleMyList() {
    myListStore.toggleItem({ ...this.media, media_type: this.mediaType });
  }

  async #loadGroundColor(details: MediaDetails) {
    const artwork = getCorsImageUrl(details.backdrop_path, "w300");
    if (!artwork) return;
    try {
      this.groundColor = (await extractGroundColor(artwork)) ?? DEFAULT_GROUND_COLOR;
    } catch (error) {
      console.warn("failed to read the artwork's color:", error);
    }
  }

  async #loadSeasons(details: MediaDetails) {
    const loads = this.seasonNumbers.map(async (season) => [season, await loadSeason(details.id, season)] as const);
    const loaded = (await Promise.allSettled(loads))
      .filter((result) => result.status === "fulfilled")
      .map((result) => result.value);
    this.seasons = Object.fromEntries(loaded);
    this.seasonsLoaded = true;
  }

  async #detectAnime(details: MediaDetails) {
    this.isAnime = await checkIsAnime(details, this.mediaType).catch(() => false);
  }

  /** the backend remembers this numbering, so picking files and tracking progress follow it too */
  async #loadAnimeNumbering() {
    const episodes = Object.entries(this.seasons).flatMap(([season, { episodes }]) =>
      episodes.map((episode) => ({
        season: Number(season),
        episode: episode.episode_number,
        airDate: episode.air_date ?? null,
      })),
    );
    if (episodes.length === 0) return;
    try {
      const find = connection.offline ? getEpisodeGroups(this.media.id) : findEpisodeGroups(this.media.id, episodes);
      this.groups = episodeGroups((await find) ?? []);
    } catch (error) {
      console.warn("anime numbering is unavailable:", error);
    }
  }

  #warmUp() {
    if (!this.resume || connection.offline) return;
    const { season, episode } = this.resume;
    const key = `${season}-${episode}`;
    if (key === this.#warmedUp) return;
    this.#warmedUp = key;
    warmUpPlayback(this.media.id, this.mediaType, season, episode).catch((error) =>
      console.error("failed to warm up playback:", error),
    );
  }
}
