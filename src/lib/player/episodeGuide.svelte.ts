import { getEpisodeGroups } from "../api/backend";
import { downloads } from "../downloads/downloadStore.svelte";
import { connection } from "../offline/connection.svelte";
import { loadSeason, loadTitleDetails } from "../offline/savedTitles";
import { episodeGroups, hasAired, listEpisodes, type EpisodeGroups, type ListedEpisode, type SeasonMap } from "../title/episodes";
import type { PlayerRequest } from "../types/player";
import type { MediaDetails } from "../types/tmdb";

/** the episodes around the one that plays. stays empty for movies */
export class EpisodeGuide {
  show = $state.raw<MediaDetails | null>(null);
  #seasons = $state.raw<SeasonMap>({});
  #groups = $state.raw<EpisodeGroups>(new Map());
  #request: PlayerRequest;

  readonly seasonNumbers = $derived(
    (this.show?.seasons ?? []).filter(({ episode_count }) => episode_count).map(({ season_number }) => season_number),
  );
  readonly current = $derived.by(() => {
    const { seasonNum } = this.#request;
    if (seasonNum === null) return null;
    return this.episodes(seasonNum)?.find((listed) => this.isPlaying(listed)) ?? null;
  });
  readonly next = $derived.by(() => {
    if (!this.current) return null;
    const { season, number } = this.current;
    const next = this.episodes(season)?.find((listed) => listed.number > number) ?? this.episodes(season + 1)?.[0];
    return next && this.canPlay(next) ? next : null;
  });

  constructor(request: PlayerRequest) {
    this.#request = request;
  }

  async load() {
    const { mediaId, mediaType, seasonNum } = this.#request;
    if (mediaType !== "tv" || seasonNum === null) return;
    const [show, groups] = await Promise.all([
      loadTitleDetails(mediaId, "tv").then(({ details }) => details).catch(() => null),
      getEpisodeGroups(mediaId).catch(() => null),
      this.loadSeason(seasonNum),
    ]);
    this.show = show;
    this.#groups = episodeGroups(groups ?? []);
    const episodes = this.episodes(seasonNum);
    const isLast = this.current !== null && episodes?.at(-1)?.number === this.current.number;
    if (isLast && this.seasonNumbers.includes(seasonNum + 1)) await this.loadSeason(seasonNum + 1);
  }

  async loadSeason(season: number) {
    if (this.#seasons[season]) return;
    try {
      const details = await loadSeason(this.#request.mediaId, season);
      this.#seasons = { ...this.#seasons, [season]: details };
    } catch (error) {
      console.error(`failed to load season ${season}:`, error);
    }
  }

  /** null until the season has loaded */
  episodes(season: number): ListedEpisode[] | null {
    return this.#seasons[season] ? listEpisodes(season, this.#seasons, this.#groups) : null;
  }

  /** false for episodes that aren't out, and for those that would need a connection */
  canPlay({ season, number, episode }: ListedEpisode): boolean {
    if (!connection.offline) return hasAired(episode);
    return downloads.find(this.#request.mediaId, "tv", season, number)?.state === "done";
  }

  /** also true for the other episodes inside the file that plays */
  isPlaying({ season, number }: ListedEpisode): boolean {
    const { seasonNum, episodeNum } = this.#request;
    const group = this.#groups.get(`${season}-${number}`) ?? [[season, number]];
    return group.some(([s, e]) => s === seasonNum && e === episodeNum);
  }
}
