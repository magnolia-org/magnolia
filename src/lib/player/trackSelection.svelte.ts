import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  downloadSubtitle, fetchExtensionSubtitles, getPackSubtitle, getTrackPreference,
  listExtensions, saveTrackPreference,
} from "../api/backend";
import { getMovieExternalIds, getTVExternalIds } from "../api/tmdb";
import { settings } from "../stores/settingsStore.svelte";
import type { OnlineSubtitle, TrackPreference } from "../types/backend";
import type { MpvTrack } from "../types/mpv";
import type { PlayerRequest } from "../types/player";
import { findLanguage } from "../utils/languages";
import { addSubtitleFile, selectTrack, setMpvOption } from "./mpv";
import {
  audioChoices, fileName, groupByLanguage, isSameLanguage, onlineSubtitle, packSubtitle, trackSubtitle,
  type AudioChoice, type SubtitleChoice,
} from "./trackChoices";
import type { VideoState } from "./videoState.svelte";

const LAST_AUDIO_KEY = "lastAudioLanguage";
const LAST_SUBTITLE_KEY = "lastSubtitleLanguage";
const SUBTITLE_FILES = [{ name: "Subtitles", extensions: ["srt", "ass", "ssa", "vtt", "sub"] }];
const OFF = "off";
// holding the offset key should save once, not on every step
const SAVE_DELAY_MS = 1000;

/** the audio and subtitles of the video: what there is, what is chosen, and remembering it */
export class TrackSelection {
  /** seconds the subtitles come later, or earlier when negative */
  offset = $state(0);
  finding = $state(false);
  /** whether an extension only searches when asked */
  canFindMore = $state(false);

  #video: VideoState;
  #request: PlayerRequest;
  #online = $state.raw<OnlineSubtitle[]>([]);
  #packPath = $state.raw<string | null>(null);
  /** where subtitles came from, by the file mpv loaded them from */
  #loadedFiles = $state.raw(new Map<string, string>());
  /** the choice on its way to mpv, which is shown as chosen already */
  #pending = $state<string | null>(null);
  #chosenByUser = false;
  #saveTimer: ReturnType<typeof setTimeout> | undefined;
  #imdbId: Promise<string | null> | undefined;

  readonly audio = $derived.by(() => audioChoices(this.#video.tracks.filter(({ track_type }) => track_type === "audio")));
  readonly #subtitleTracks = $derived.by(() => this.#video.tracks.filter(({ track_type }) => track_type === "sub"));
  readonly subtitles = $derived.by(() => [
    ...this.#subtitleTracks.filter((track) => !this.#sourceOf(track)).map(trackSubtitle),
    ...(this.#packPath ? [packSubtitle(this.#packPath)] : []),
    ...this.#online.map(onlineSubtitle),
  ]);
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
  }

  /** looks for subtitles of this episode or movie, wherever they may be */
  async findSubtitles() {
    this.#findPack();
    this.#checkManualExtensions();
    this.#addOnline(await this.#searchExtensions({ automatic: true }));
  }

  /** also asks the extensions that only search when told to */
  async findMore() {
    this.finding = true;
    this.#addOnline(await this.#searchExtensions({ automatic: false }));
    this.finding = false;
  }

  /** picks what was used the last time, once mpv knows the tracks and the search is done */
  async restore(searchDone: Promise<void>) {
    const { magnetLink } = this.#request;
    const saved = magnetLink ? await getTrackPreference(magnetLink).catch(() => null) : null;
    this.#restoreAudio(saved);
    if (saved?.subtitle_offset) this.#applyOffset(saved.subtitle_offset);
    if (saved?.subtitle_track_id) {
      selectTrack("subtitles", saved.subtitle_track_id);
      return;
    }
    await Promise.all([searchDone, settings.loaded]);
    const language = findLanguage(
      saved?.subtitle_language || localStorage.getItem(LAST_SUBTITLE_KEY) || settings.values.subtitle_language,
    );
    const current = this.subtitles.find(({ id }) => id === this.chosenSubtitle);
    if (!language || this.#chosenByUser || isSameLanguage(current?.language ?? null, language)) return;
    const online = this.subtitles.filter((choice) => choice.online);
    const match = online.find((choice) => choice.language?.code === language.code)
      ?? online.find((choice) => isSameLanguage(choice.language, language));
    if (match) await this.#load(match);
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
  }

  async loadSubtitleFile() {
    const path = await openFileDialog({ multiple: false, filters: SUBTITLE_FILES });
    if (!path) return;
    this.#chosenByUser = true;
    await addSubtitleFile(path).catch(logged("failed to load the subtitle file"));
  }

  shiftOffset(seconds: number) {
    // in tenths, or the steps add up to numbers such as 0.30000000000000004
    this.#applyOffset(Math.round((this.offset + seconds) * 10) / 10);
    clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => this.#save(), SAVE_DELAY_MS);
  }

  get #target() {
    const { mediaId, mediaType, seasonNum: season, episodeNum: episode } = this.#request;
    return { mediaId, mediaType, season, episode };
  }

  /** the choice an mpv track was loaded for, so it doesn't list twice */
  #sourceOf(track: MpvTrack): string | undefined {
    return track.external_filename ? this.#loadedFiles.get(fileName(track.external_filename)) : undefined;
  }

  async #load(choice: SubtitleChoice | null) {
    this.#pending = choice?.id ?? OFF;
    try {
      const track = choice && (choice.track ?? this.#subtitleTracks.find((other) => this.#sourceOf(other) === choice.id));
      if (!choice) await selectTrack("subtitles", null);
      else if (track) await selectTrack("subtitles", track.id);
      else await this.#addToMpv(choice);
    } catch (error) {
      console.error("failed to load the subtitles:", error);
    } finally {
      this.#pending = null;
    }
  }

  async #addToMpv(choice: SubtitleChoice) {
    const path = choice.online ? await downloadSubtitle(choice.id) : choice.id;
    // another choice may have been made while this one was downloading
    if (this.#pending !== choice.id) return;
    this.#loadedFiles = new Map(this.#loadedFiles).set(fileName(path), choice.id);
    await addSubtitleFile(path);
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
    this.canFindMore = extensions.some(
      ({ enabled, manifest }) => enabled && manifest.type === "subtitles" && !manifest.can_auto_fetch,
    );
  }

  async #searchExtensions({ automatic }: { automatic: boolean }): Promise<OnlineSubtitle[]> {
    this.#imdbId ??= this.#findImdbId();
    const imdbId = await this.#imdbId;
    return fetchExtensionSubtitles(this.#target, { imdbId, automatic })
      .catch(logged("failed to load subtitles from extensions"));
  }

  #findImdbId(): Promise<string | null> {
    const { mediaId, mediaType } = this.#request;
    return (mediaType === "tv" ? getTVExternalIds(mediaId) : getMovieExternalIds(mediaId))
      .then(({ imdb_id }) => imdb_id ?? null)
      .catch(() => null);
  }

  #addOnline(found: OnlineSubtitle[]) {
    const known = new Set(this.#online.map(({ url }) => url));
    this.#online = [...this.#online, ...found.filter(({ url }) => !known.has(url))];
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
    }).catch(logged("failed to save the track preference"));
  }
}

function logged(message: string) {
  return (error: unknown) => {
    console.error(`${message}:`, error);
    return [];
  };
}
