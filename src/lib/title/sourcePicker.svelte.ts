import { assignEpisodeTorrents, autoAssignFiles, getSavedSelection, getTorrentFiles, saveSelection } from "../api/backend";
import { startTorrentSearch, type TorrentSearch } from "../api/torrentSearch";
import { downloads } from "../downloads/downloadStore.svelte";
import { requestDownload } from "../downloads/requestDownload";
import { connection } from "../offline/connection.svelte";
import { playRemembered, startPlayback } from "../player/startPlayback";
import type { FileAssignment } from "../sources/fileMapping.svelte";
import type { ReleaseSet } from "../sources/releaseSets";
import type { MediaFile } from "../types/backend";
import type { PlaybackSource, PlaybackTarget } from "../types/player";
import type { SearchSnapshot, TorrentResult, TorrentSearchRequest } from "../types/search";
import { releaseYear } from "../utils/format";
import { magnetName } from "../utils/magnet";
import { mediaTitle } from "../utils/media";
import type { EpisodeTarget } from "./playTarget";
import type { TitleState } from "./titleState.svelte";

interface SearchDialog extends SearchSnapshot {
  /** the query made from the title, which a custom one can be reset to */
  originalQuery: string;
  running: boolean;
}

interface FileDialog {
  magnetLink: string;
  handleId: number | null;
  files: MediaFile[];
}

interface PickerError {
  title: string;
  message: string;
  details: string;
}

const EMPTY_SEARCH: SearchSnapshot = {
  query: "",
  mediaType: "",
  note: "",
  anime: null,
  jobs: [],
  results: [],
  done: false,
};

/** finds the file to play or download: the saved one, or a torrent the user picks, and a file in it when none matches */
export class SourcePicker {
  search = $state.raw<SearchDialog | null>(null);
  fileDialog = $state.raw<FileDialog | null>(null);
  error = $state.raw<PickerError | null>(null);
  target = $state.raw<EpisodeTarget | null>(null);
  /** the picked torrent, or set of them, while the files load */
  selecting = $state.raw<TorrentResult | null>(null);
  /** what the episode played from until now */
  lastUsedTorrent = $state("");
  /** the episodes to download once they have a source. empty when the pick is for playing */
  toDownload = $state.raw<EpisodeTarget[]>([]);

  readonly #title: TitleState;
  #activeSearch: TorrentSearch | null = null;

  constructor(title: TitleState) {
    this.#title = title;
  }

  /** plays the download or the saved source, or lets the user pick one */
  async play(target: EpisodeTarget, { changeSource = false } = {}) {
    this.target = target;
    this.toDownload = [];
    const { media, mediaType } = this.#title;
    if (!changeSource && downloads.find(media.id, mediaType, target.season, target.episode)) {
      playRemembered(this.#playbackTarget(target));
      return;
    }
    if (connection.offline) return;
    const saved = await this.#savedSelection(target);
    if (saved && !changeSource) {
      this.#startPlayback({ magnetLink: saved.magnet_link, fileIndex: saved.file_index, handleId: null });
      return;
    }
    this.lastUsedTorrent = saved ? magnetName(saved.magnet_link) : "";
    await this.#openSearch();
  }

  /** downloads what the picked torrents hold, then lets the user pick one for what is left */
  async download(targets: EpisodeTarget[], pickedMagnets: string[] = []) {
    try {
      this.toDownload = await requestDownload(this.#title, targets, { pickedMagnets });
    } catch (error) {
      this.#fail("Couldn't download", "The download couldn't be started.", error);
      return;
    }
    const [next] = this.toDownload;
    if (!next) return;
    this.target = next;
    const saved = await this.#savedSelection(next);
    this.lastUsedTorrent = saved ? magnetName(saved.magnet_link) : "";
    await this.#openSearch();
  }

  /** searches again with other trackers or the user's own words. no query searches for the title */
  async searchAgain(trackers: string[], query: string | null) {
    await this.#runSearch({ query, trackers });
  }

  closeSearch() {
    this.#stopSearch();
    this.search = null;
    this.selecting = null;
    this.target = null;
  }

  async selectTorrent(torrent: TorrentResult) {
    // the pick is made, so the trackers still answering can stop
    this.#stopSearch();
    const { target } = this;
    if (!target) return;
    this.selecting = torrent;
    const { magnet_link: magnetLink } = torrent;
    const { media, mediaType } = this.#title;
    try {
      const { handle_id: handleId, files } = await getTorrentFiles(magnetLink, target, mediaType);
      const match = await autoAssignFiles(media.id, mediaType, target, magnetLink, files);
      if (this.selecting !== torrent) return;
      if (match) {
        this.search = null;
        this.#use({ magnetLink, fileIndex: match.index, handleId });
      } else if (files.length > 0) {
        this.search = null;
        this.fileDialog = { magnetLink, handleId, files };
      } else {
        this.#fail("No video files", "This torrent has no video files Magnolia can play. Pick a different source.");
      }
    } catch (error) {
      // a canceled pick may fail quietly
      if (this.selecting !== torrent) return;
      this.#fail(
        "Couldn't load torrent",
        "The torrent's file list never arrived. It may have too few seeders, so try again or pick a different source.",
        error,
      );
    } finally {
      if (this.selecting === torrent) this.selecting = null;
    }
  }

  /** downloads each episode from its own torrent. those that couldn't be found are asked for again */
  async selectSet({ pack, releases }: ReleaseSet) {
    this.#stopSearch();
    this.selecting = pack;
    const { media, mediaType } = this.#title;
    try {
      const found = await assignEpisodeTorrents(media.id, mediaType, releases);
      if (this.selecting !== pack) return;
      if (found === 0) {
        this.#fail("Couldn't load torrents", "None of the file lists arrived. Try again or pick a different source.");
        return;
      }
      this.search = null;
      await this.download(this.toDownload, releases.map((release) => release.magnet_link));
    } catch (error) {
      if (this.selecting === pack) this.#fail("Couldn't load torrents", "The episodes couldn't be assigned.", error);
    } finally {
      if (this.selecting === pack) this.selecting = null;
    }
  }

  /** back to the list of torrents */
  cancelSelection() {
    this.selecting = null;
  }

  async confirmFiles(assignments: FileAssignment[]) {
    const { fileDialog, target } = this;
    this.closeFiles();
    if (!fileDialog || !target || assignments.length === 0) return;

    const { magnetLink, handleId } = fileDialog;
    try {
      for (const { file, season, episode } of assignments) {
        await saveSelection(this.#title.media.id, season, episode, magnetLink, file);
      }
    } catch (error) {
      this.#fail("Couldn't save", "Your file assignments couldn't be saved.", error);
      return;
    }
    const isWanted = ({ season, episode }: FileAssignment) => season === target.season && episode === target.episode;
    const { file, season, episode } = assignments.find(isWanted) ?? assignments[0]!;
    this.target = { season, episode };
    this.#use({ magnetLink, fileIndex: file.index, handleId });
  }

  closeFiles() {
    this.fileDialog = null;
  }

  dismissError() {
    this.error = null;
  }

  /** a pick often covers several episodes, so all that are wanted are asked for again */
  #use(source: PlaybackSource) {
    if (this.toDownload.length > 0) this.download(this.toDownload, [source.magnetLink]);
    else this.#startPlayback(source);
  }

  #startPlayback(source: PlaybackSource) {
    if (this.target) startPlayback(this.#playbackTarget(this.target), source);
  }

  #playbackTarget({ season, episode }: EpisodeTarget): PlaybackTarget {
    const { media, details, mediaType } = this.#title;
    const isMovie = mediaType === "movie";
    return {
      media: { ...media, ...details },
      mediaType,
      season: isMovie ? null : season,
      episode: isMovie ? null : episode,
    };
  }

  async #savedSelection({ season, episode }: EpisodeTarget) {
    try {
      return await getSavedSelection(this.#title.media.id, season, episode);
    } catch (error) {
      console.error("failed to read the saved source:", error);
      return null;
    }
  }

  async #openSearch() {
    const query = mediaTitle(this.#title.details ?? this.#title.media);
    this.search = { ...EMPTY_SEARCH, query, originalQuery: query, running: true };
    await this.#runSearch({ query: null, trackers: null });
  }

  async #runSearch(options: Pick<TorrentSearchRequest, "query" | "trackers">) {
    const { target } = this;
    if (!target) return;
    const imdbId = await this.#title.imdbId();
    if (this.target !== target || !this.search) return;

    const { originalQuery } = this.search;
    this.search = { ...EMPTY_SEARCH, query: options.query ?? originalQuery, originalQuery, running: true };
    const search = startTorrentSearch(this.#searchRequest(target, imdbId, options), (snapshot) => {
      if (search !== this.#activeSearch || !this.search) return;
      const query = snapshot.query || this.search.query;
      this.search = { ...this.search, ...snapshot, query, originalQuery: options.query ? originalQuery : query };
    });
    this.#activeSearch = search;
    try {
      await search.promise;
    } catch (error) {
      console.error("torrent search failed:", error);
    } finally {
      if (search === this.#activeSearch && this.search) this.search = { ...this.search, running: false };
    }
  }

  #searchRequest(
    target: EpisodeTarget,
    imdbId: string | null,
    options: Pick<TorrentSearchRequest, "query" | "trackers">,
  ): TorrentSearchRequest {
    const { media, mediaType, seasons } = this.#title;
    const details = this.#title.details ?? media;
    const episode = seasons[target.season]?.episodes.find(({ episode_number }) => episode_number === target.episode);
    return {
      tmdbId: media.id,
      mediaType,
      title: mediaTitle(details),
      genreIds: (details.genres ?? []).map((genre) => genre.id),
      releaseYear: releaseYear(details),
      ...target,
      imdbId,
      originalLanguage: details.original_language ?? null,
      seasonEpisodeCounts: this.#seasonEpisodeCounts(),
      episodeAirDate: episode?.air_date ?? null,
      wanted: this.toDownload,
      ...options,
    };
  }

  #seasonEpisodeCounts(): Record<number, number> {
    const numbered = (this.#title.details?.seasons ?? []).filter((season) => season.season_number > 0);
    return Object.fromEntries(numbered.map((season) => [season.season_number, season.episode_count ?? 0]));
  }

  #stopSearch() {
    this.#activeSearch?.cancel();
    this.#activeSearch = null;
    if (this.search) this.search = { ...this.search, running: false };
  }

  #fail(title: string, message: string, error?: unknown) {
    if (error) console.error(`${title}:`, error);
    this.error = { title, message, details: error ? String(error) : "" };
  }
}
