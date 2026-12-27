import { settings } from "../stores/settingsStore.svelte";
import { watchProgressStore } from "../stores/watchProgressStore";
import type { PlayerRequest } from "../types/player";
import { episodeKey, titleKey } from "../utils/episodeKeys";
import { untrack } from "svelte";
import { get } from "svelte/store";
import { ChapterPrompts } from "./chapterPrompts.svelte";
import { ControlsVisibility } from "./controlsVisibility.svelte";
import { EpisodeGuide } from "./episodeGuide.svelte";
import { ExternalPlayback } from "./externalPlayback.svelte";
import { listenToMpv, playVideo, stopVideo, setMpvOption } from "./mpv";
import { playback } from "./playbackSession.svelte";
import { PlayerWindow } from "./playerWindow.svelte";
import { ProgressReporter } from "./progressReporter";
import { resolveStream } from "./resolveStream";
import { playRemembered } from "./startPlayback";
import { describeStreamError, StreamMonitor } from "./streamMonitor.svelte";
import { subtitleStyle } from "./subtitleStyle.svelte";
import { TrackSelection } from "./trackSelection.svelte";
import { applyScaling, getScalingMode, toScalingLevel, type ScalingMode } from "./videoScaling";
import { VideoState } from "./videoState.svelte";
import { volume } from "./volume.svelte";

export type PanelId = "tracks" | "subtitleStyle" | "episodes" | "chapters" | "settings" | "statistics";

/** panels opened from another one, which their back arrow returns to */
const PARENT_PANELS: Partial<Record<PanelId, PanelId>> = { subtitleStyle: "tracks", statistics: "settings" };

// mpv lists the tracks shortly after it opened the file
const TRACKS_DELAY_MS = 500;

/** everything behind one playing video. mounted with the player and gone with it */
export class Player {
  readonly request: PlayerRequest;
  readonly video = new VideoState();
  readonly window = new PlayerWindow(() => this.video.aspect);
  readonly external = new ExternalPlayback();
  readonly guide: EpisodeGuide;
  readonly tracks: TrackSelection;
  readonly prompts: ChapterPrompts;
  readonly stream = new StreamMonitor((error) => this.#failStream(error));
  readonly controls = new ControlsVisibility(
    () => !this.video.playing || this.scrubbing || this.panel !== null || this.prompts.held,
  );

  panel = $state<PanelId | null>(null);
  /** the seek bar is being dragged */
  scrubbing = $state(false);
  scalingMode = $state<ScalingMode | null>(null);

  #progress: ProgressReporter;
  #streamUrl = "";
  #stopped = new AbortController();
  #unlisten: (() => void)[] = [];

  constructor(request: PlayerRequest) {
    this.request = request;
    this.guide = new EpisodeGuide(request);
    this.tracks = new TrackSelection(request, this.video);
    this.prompts = new ChapterPrompts(this.video, this.guide);
    this.#progress = new ProgressReporter(request, this.video, this.guide);

    // "auto-safe" is mpv's own default: only layouts the audio device says it can play
    $effect(() => {
      setMpvOption("audio-channels", settings.values.force_stereo_audio ? "stereo" : "auto-safe");
    });
    $effect(() => {
      if (this.scalingMode) applyScaling(this.scalingMode, toScalingLevel(settings.values.video_scaling));
    });
    // the player still buffers for a moment after it opened the stream
    $effect(() => {
      const { stats } = this.stream;
      if (stats) untrack(() => playback.reportBuffering(stats.peers, stats.download_speed));
    });
  }

  async start() {
    volume.apply();
    getScalingMode().then((mode) => (this.scalingMode = mode));
    this.guide.load();
    this.#progress.start();
    const subtitlesFound = this.tracks.findSubtitles();

    const unlisten = await Promise.all([
      this.window.watch(),
      listenToMpv({
        "mpv-progress-update": (progress) => this.video.readProgress(progress),
        "mpv-seekable-ranges": (ranges) => (this.video.cached = ranges),
        "mpv-tracks-update": (tracks) => (this.video.tracks = tracks),
        "mpv-chapters-update": (chapters) => this.video.readChapters(chapters),
        "subtitle-sync-status": (status) => this.tracks.readSyncStatus(status),
        "mpv-playback-completed": () => this.#progress.complete(),
        "mpv-end-file": (reason) => this.#handleEnd(reason),
        file_loaded: () => this.#handleLoaded(subtitlesFound),
        resize_window: (size) => this.video.readSize(size) && this.window.refit(),
      }),
    ]);
    if (this.#stopped.signal.aborted) unlisten.forEach((stop) => stop());
    else {
      this.#unlisten = unlisten;
      await this.#openStream();
    }
  }

  stop() {
    this.#stopped.abort();
    this.#unlisten.forEach((stop) => stop());
    this.#progress.stop();
    this.stream.stop();
    stopVideo();
    this.window.leaveMini();
  }

  togglePanel(panel: PanelId) {
    this.panel = this.panel === panel ? null : panel;
  }

  /** returns to the panel this one was opened from, or closes it */
  leavePanel() {
    this.panel = (this.panel && PARENT_PANELS[this.panel]) ?? null;
  }

  /** the prompt comes back with the controls after its time is up */
  get promptVisible(): boolean {
    return this.prompts.countingDown || this.controls.visible;
  }

  playNext() {
    const { next } = this.guide;
    if (!next) return;
    // moving on means this one is done
    this.#progress.complete();
    this.playEpisode(next.season, next.number);
  }

  playEpisode(season: number, episode: number) {
    const { metadata, mediaId } = this.request;
    playRemembered({ media: { ...metadata, id: mediaId }, mediaType: "tv", season, episode });
  }

  /** a finished download has nothing left to buffer and no torrent */
  get playsFromDisk(): boolean {
    return this.request.savedFileUrl !== null;
  }

  async openExternally() {
    if (!(await this.external.open(this.#streamUrl, this.request.title))) return;
    this.video.setPlaying(false);
    this.panel = null;
    this.window.leaveMini();
  }

  returnFromExternal() {
    this.external.active = false;
    this.video.setPlaying(true);
  }

  async #openStream() {
    const { handleId, fileIndex, seasonNum, episodeNum, initialTimestamp } = this.request;
    const stream = await resolveStream(
      { ...this.request, season: seasonNum, episode: episodeNum, resumeFraction: this.#resumeFraction() },
      this.#stopped.signal,
    );
    if (!stream) return;
    this.#streamUrl = stream.url;
    if (stream.isTorrent && handleId !== null && fileIndex !== null) this.stream.start(handleId, fileIndex);
    try {
      // the loading screen goes once mpv says the file is open
      const tracks = await this.tracks.firstTracks();
      if (this.#stopped.signal.aborted) return;
      await playVideo(stream.url, initialTimestamp > 0 ? initialTimestamp : null, tracks);
    } catch (error) {
      console.error("failed to open the stream:", error);
      playback.fail("The player couldn't open this file.");
    }
  }

  /** where playback resumes, from 0 to 1, going by the length saved last time */
  #resumeFraction(): number | null {
    const { mediaId, mediaType, seasonNum, episodeNum, initialTimestamp } = this.request;
    const key = seasonNum !== null && episodeNum !== null
      ? episodeKey(mediaId, seasonNum, episodeNum)
      : titleKey(mediaId, mediaType);
    const duration = get(watchProgressStore)[key]?.duration;
    const fraction = duration ? initialTimestamp / duration : 0;
    return fraction > 0 && fraction < 1 ? fraction : null;
  }

  #handleLoaded(subtitlesFound: Promise<void>) {
    playback.finishLoading();
    this.controls.show();
    // still from the file before
    this.video.cached = [];
    setTimeout(() => {
      if (this.#stopped.signal.aborted) return;
      subtitleStyle.apply();
      this.tracks.restore(subtitlesFound);
    }, TRACKS_DELAY_MS);
  }

  async #handleEnd(reason: string) {
    this.video.playing = false;
    if (reason !== "eof") return;
    // a torrent that died looks like the end of the file too
    const died = await this.stream.checkError();
    if (!died && settings.values.autoplay_next_episode) this.playNext();
  }

  #failStream(error: string) {
    console.error("the torrent stopped with an error:", error);
    stopVideo();
    this.video.playing = false;
    playback.fail(describeStreamError(error));
  }
}
