import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  downloadSubtitle, findSubtitles, getPackSubtitle, getSubtitlePick, getTrackPreference, listExtensions,
  saveSubtitlePick, saveTrackPreference,
} from "../api/backend";
import { getEpisodeExternalIds, getMovieExternalIds, getTVExternalIds } from "../api/tmdb";
import { connection } from "../offline/connection.svelte";
import { settings } from "../stores/settingsStore.svelte";
import type { OnlineSubtitle, SubtitlePick, TrackPreference } from "../types/backend";
import type { MpvTrack, SyncStatus } from "../types/mpv";
import type { PlayerRequest } from "../types/player";
import type { MediaType } from "../types/tmdb";
import { findLanguage } from "../utils/languages";
import {
  addSubtitleFile, selectTrack, setMpvOption, startSubtitleSync, stopSubtitleSync, type FirstTracks,
} from "./mpv";
import {
  audioChoices, describePick, fileName, findPick, groupByLanguage, isSameLanguage, onlineSubtitle, packSubtitle,
  trackSubtitle,
  type AudioChoice, type SubtitleChoice,
} from "./trackChoices";
import type { VideoState } from "./videoState.svelte";

const LAST_AUDIO_KEY = "lastAudioLanguage";
const LAST_SUBTITLE_KEY = "lastSubtitleLanguage";
const SUBTITLE_FILES = [{ name: "Subtitles", extensions: ["srt", "ass", "ssa", "vtt", "sub"] }];
const OFF = "off";
const FALLBACK_LANGUAGE = "en";
// a file can be gone from the site, but asking for all of them would take forever
const MAX_DOWNLOAD_TRIES = 3;
// holding the offset key should save once, not on every step
const SAVE_DELAY_MS = 1000;

/** the audio and subtitles of the video: what there is, what is chosen, and remembering it */
export class TrackSelection {
  /** seconds the subtitles come later, or earlier when negative */
  offset = $state(0);
  finding = $state(false);
  /** null unless subtitles from outside the video are being synced */
  syncStatus = $state.raw<SyncStatus | null>(null);

  #video: VideoState;
  #request: PlayerRequest;
  /** the best first */
  #online = $state.raw<OnlineSubtitle[]>([]);
  /** also shows subtitles made for other kinds of releases */
  #showsAll = $state(false);
  /** whether an extension only searches when asked */
  #hasManualExtensions = $state(false);
  #packPath = $state.raw<string | null>(null);
  /** where subtitles came from, by the file mpv loaded them from */
  #loadedFiles = $state.raw(new Map<string, string>());
  /** the choice on its way to mpv, which is shown as chosen already */
  #pending = $state<string | null>(null);
  #chosenByUser = false;
  /** the offset comes on top of an automatic sync, or there is none */
  #synced = false;
  #saveTimer: ReturnType<typeof setTimeout> | undefined;
  #ids: ReturnType<typeof findIds> | undefined;
  /** what was picked in another episode of the show */
  #pick: Promise<SubtitlePick | null>;
  /** what was chosen for this torrent */
  #saved: Promise<TrackPreference | null>;

  readonly audio = $derived.by(() => audioChoices(this.#video.tracks.filter(({ track_type }) => track_type === "audio")));
  readonly #subtitleTracks = $derived.by(() => this.#video.tracks.filter(({ track_type }) => track_type === "sub"));
  readonly subtitles = $derived.by(() => [
    ...this.#subtitleTracks.filter((track) => !this.#sourceOf(track)).map(trackSubtitle),
    ...(this.#packPath ? [packSubtitle(this.#packPath)] : []),
    ...this.#online.filter((subtitle) => this.#showsAll || subtitle.is_suggested).map(onlineSubtitle),
  ]);
  readonly canFindMore = $derived(
    this.#hasManualExtensions || (!this.#showsAll && this.#online.some((subtitle) => !subtitle.is_suggested)),
  );
  readonly subtitleGroups = $derived(groupByLanguage(this.subtitles));
  readonly chosenSubtitle = $derived.by(() => {
    if (this.#pending) return this.#pending;
    const track = this.#subtitleTracks.find(({ selected }) => selected);
    return track ? (this.#sourceOf(track) ?? `track:${track.id}`) : OFF;
  });
  readonly subtitlesOff = $derived(this.chosenSubtitle === OFF);

  constructor(request: PlayerRequest, video: VideoState) {
    this.#request = request;
    this.#video = video;
    const { mediaId, mediaType, magnetLink } = request;
    this.#saved = magnetLink ? getTrackPreference(magnetLink).catch(() => null) : Promise.resolve(null);
    this.#pick = mediaType === "tv" ? getSubtitlePick(mediaId).catch(() => null) : Promise.resolve(null);
  }

  /** looks for subtitles of this episode or movie, wherever they may be */
  async findSubtitles() {
    this.#findPack();
    this.#checkManualExtensions();
    this.#addOnline(await this.#searchExtensions({ automatic: true }));
  }

  /** shows everything there is, and asks the extensions that only search when told to */
  async findMore() {
    this.#showsAll = true;
    this.finding = true;
    this.#addOnline(await this.#searchExtensions({ automatic: false }));
    this.finding = false;
  }

  /** what `restore` will most likely pick, as changing tracks right after the start makes the video stop */
  async firstTracks(): Promise<FirstTracks> {
    const [saved, pick] = await Promise.all([this.#saved, this.#pick, settings.loaded]);
    const subtitles = findLanguage(
      pick?.language || localStorage.getItem(LAST_SUBTITLE_KEY) || settings.values.subtitle_language,
    );
    return {
      audio_language: saved?.audio_language || localStorage.getItem(LAST_AUDIO_KEY),
      subtitle_track: saved?.subtitle_track_id ?? null,
      // those from outside the video are loaded later
      subtitle_language: saved?.subtitle_language ? null : (subtitles?.code ?? null),
    };
  }

  /** picks what was used the last time, once mpv knows the tracks and the search is done */
  async restore(searchDone: Promise<void>) {
    const saved = await this.#saved;
    this.#restoreAudio(saved);
    if (saved?.subtitle_offset) {
      this.#synced = saved.subtitle_synced;
      this.#applyOffset(saved.subtitle_offset);
    }
    if (saved?.subtitle_track_id) {
      selectTrack("subtitles", saved.subtitle_track_id);
      return;
    }
    await Promise.all([searchDone, settings.loaded]);
    if (await this.#restorePick()) return;
    const language = findLanguage(
      saved?.subtitle_language || localStorage.getItem(LAST_SUBTITLE_KEY) || settings.values.subtitle_language,
    );
    const current = this.subtitles.find(({ id }) => id === this.chosenSubtitle);
    const speaks = (choice: SubtitleChoice | undefined) => isSameLanguage(choice?.language ?? null, language);
    if (!language || this.#chosenByUser || (speaks(current) && current?.kind !== "Forced")) return;

    const matches = this.subtitles
      .filter((choice) => speaks(choice) && choice.kind !== "Forced")
      // the exact language before its variants
      .toSorted((a, b) => Number(b.language?.code === language.code) - Number(a.language?.code === language.code));
    // what is part of the video is always in time, so only a choice made for this torrent beats it
    const embedded = saved?.subtitle_language ? undefined : matches.find(({ track }) => track && !track.external);
    const online = matches.filter((choice) => choice.online).slice(0, MAX_DOWNLOAD_TRIES);
    for (const choice of embedded ? [embedded] : online) {
      if (this.#chosenByUser || (await this.#load(choice))) return;
    }
  }

  chooseAudio({ track }: AudioChoice) {
    selectTrack("audio", track.id);
    if (track.lang) localStorage.setItem(LAST_AUDIO_KEY, track.lang);
    // mpv confirms later, so mark it already
    this.#video.tracks = this.#video.tracks.map((other) =>
      other.track_type === "audio" ? { ...other, selected: other.id === track.id } : other,
    );
    this.#save();
  }

  async chooseSubtitle(choice: SubtitleChoice | null) {
    this.#chosenByUser = true;
    await this.#load(choice);
    const language = choice?.online && (choice.online.lang || choice.online.language);
    if (language) localStorage.setItem(LAST_SUBTITLE_KEY, language);
    this.#save(choice);
    const { mediaId, mediaType } = this.#request;
    if (mediaType !== "tv") return;
    const pick = choice && describePick(choice, this.subtitles);
    saveSubtitlePick(mediaId, pick).catch(logged("failed to save the subtitle pick"));
  }

  async loadSubtitleFile() {
    const path = await openFileDialog({ multiple: false, filters: SUBTITLE_FILES });
    if (!path) return;
    this.#chosenByUser = true;
    await addSubtitleFile(path).then(() => this.#sync()).catch(logged("failed to load the subtitle file"));
  }

  readSyncStatus(status: SyncStatus) {
    this.syncStatus = status;
    // the backend moves them again after the next start
    if (status.state === "moved") this.#synced = true;
  }

  shiftOffset(seconds: number) {
    // moving them by hand and automatically would add up
    if (!this.#synced) {
      this.syncStatus = null;
      stopSubtitleSync();
    }
    // in tenths, or the steps add up to numbers such as 0.30000000000000004
    this.#applyOffset(Math.round((this.offset + seconds) * 10) / 10);
    clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => this.#save(), SAVE_DELAY_MS);
  }

  get #target(): Target {
    const { mediaId, mediaType, seasonNum: season, episodeNum: episode } = this.#request;
    return { mediaId, mediaType, season, episode };
  }

  /** the choice an mpv track was loaded for, so it doesn't list twice */
  #sourceOf(track: MpvTrack): string | undefined {
    return track.external_filename ? this.#loadedFiles.get(fileName(track.external_filename)) : undefined;
  }

  /** false when it failed */
  async #load(choice: SubtitleChoice | null): Promise<boolean> {
    this.#pending = choice?.id ?? OFF;
    try {
      const track = choice && (choice.track ?? this.#subtitleTracks.find((other) => this.#sourceOf(other) === choice.id));
      if (!choice) await selectTrack("subtitles", null);
      else if (track) await selectTrack("subtitles", track.id);
      else await this.#addToMpv(choice);
      await this.#sync();
      return true;
    } catch (error) {
      console.error("failed to load the subtitles:", error);
      return false;
    } finally {
      this.#pending = null;
    }
  }

  async #addToMpv(choice: SubtitleChoice) {
    const path = choice.online ? await downloadSubtitle(choice.online) : choice.id;
    // another choice may have been made while this one was downloading
    if (this.#pending !== choice.id) return;
    this.#loadedFiles = new Map(this.#loadedFiles).set(fileName(path), choice.id);
    await addSubtitleFile(path);
  }

  /** loads what is like the subtitles picked in another episode. false when there is nothing */
  async #restorePick(): Promise<boolean> {
    const pick = await this.#pick;
    const choice = pick && findPick(pick, this.subtitles, this.#online.map(onlineSubtitle));
    if (!choice || this.#chosenByUser) return false;
    // what is chosen has to be in the list
    if (!choice.online?.is_suggested) this.#showsAll = true;
    return this.#load(choice);
  }

  #restoreAudio(saved: TrackPreference | null) {
    const tracks = this.audio.map(({ track }) => track);
    const savedTrack = tracks.find(({ id }) => id === saved?.audio_track_id);
    const language = saved?.audio_language || (savedTrack ? null : localStorage.getItem(LAST_AUDIO_KEY));
    // ids differ between releases, so a language chosen in another one decides
    const track = !savedTrack || (language && savedTrack.lang !== language)
      ? (tracks.find(({ lang }) => language && lang === language) ?? savedTrack)
      : savedTrack;
    if (track && !track.selected) selectTrack("audio", track.id);
  }

  /** an offset found by hand already makes up for what a sync would */
  async #sync() {
    await settings.loaded;
    this.syncStatus = null;
    if (settings.values.sync_subtitles && (this.offset === 0 || this.#synced)) await startSubtitleSync();
    else await stopSubtitleSync();
  }

  #applyOffset(seconds: number) {
    this.offset = seconds;
    setMpvOption("sub-delay", seconds);
  }

  async #findPack() {
    const { mediaId, mediaType, season, episode } = this.#target;
    if (mediaType !== "tv" || season === null || episode === null) return;
    this.#packPath = await getPackSubtitle(mediaId, season, episode).catch(() => null);
  }

  async #checkManualExtensions() {
    const extensions = await listExtensions().catch(() => []);
    this.#hasManualExtensions = extensions.some(
      ({ enabled, manifest }) => enabled && manifest.type === "subtitles" && !manifest.can_auto_fetch,
    );
  }

  async #searchExtensions({ automatic }: { automatic: boolean }): Promise<OnlineSubtitle[]> {
    if (connection.offline) return [];
    this.#ids ??= findIds(this.#target);
    const [ids, pick] = await Promise.all([this.#ids, this.#pick, settings.loaded]);
    const { magnetLink, fileIndex } = this.#request;
    const torrent = magnetLink !== null && fileIndex !== null ? { magnetLink, fileIndex } : null;
    return findSubtitles({ ...this.#target, ...ids, languages: this.#wantedLanguages(pick), torrent }, { automatic })
      .catch(logged("failed to find subtitles"));
  }

  #wantedLanguages(pick: SubtitlePick | null): string[] {
    const wanted = [pick?.language, localStorage.getItem(LAST_SUBTITLE_KEY), settings.values.subtitle_language];
    const codes = wanted.flatMap((language) => findLanguage(language)?.code ?? []);
    return codes.length ? [...new Set(codes)] : [FALLBACK_LANGUAGE];
  }

  #addOnline(found: OnlineSubtitle[]) {
    const known = new Set(this.#online.map(({ url }) => url));
    this.#online = [...this.#online, ...found.filter(({ url }) => !known.has(url))]
      .toSorted((a, b) => b.score - a.score);
  }

  /** saves for this torrent. `choice` is passed when it was just made and mpv doesn't show it yet */
  #save(choice = this.subtitles.find(({ id }) => id === this.chosenSubtitle) ?? null) {
    const { magnetLink } = this.#request;
    if (!magnetLink) return;
    const audio = this.audio.find(({ track }) => track.selected)?.track;
    saveTrackPreference(magnetLink, {
      audio_track_id: audio?.id ?? null,
      audio_language: audio?.lang || null,
      subtitle_track_id: choice?.track && !choice.track.external ? choice.track.id : null,
      subtitle_language: choice?.online ? choice.online.lang || choice.online.language : null,
      subtitle_offset: this.offset || null,
      subtitle_synced: this.#synced,
    }).catch(logged("failed to save the track preference"));
  }
}

interface Target {
  mediaId: number;
  mediaType: MediaType;
  season: number | null;
  episode: number | null;
}

/** what subtitle sites know the title by. null where it can't be found out */
async function findIds({ mediaId, mediaType, season, episode }: Target) {
  const none = () => ({ imdb_id: null, tvdb_id: null });
  const isEpisode = mediaType === "tv" && season !== null && episode !== null;
  const [title, single] = await Promise.all([
    (mediaType === "tv" ? getTVExternalIds(mediaId) : getMovieExternalIds(mediaId)).catch(none),
    isEpisode ? getEpisodeExternalIds(mediaId, season, episode).catch(none) : none(),
  ]);
  return { imdbId: title.imdb_id || null, tvdbId: title.tvdb_id || null, episodeImdbId: single.imdb_id || null };
}

function logged(message: string) {
  return (error: unknown) => {
    console.error(`${message}:`, error);
    return [];
  };
}
