import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { MpvEvents } from "../types/mpv";

function logFailure(error: unknown) {
  // mpv refuses most commands between two files, which is harmless
  console.warn("mpv refused a command:", error);
}

/** the tracks a video starts with. null leaves the choice to mpv */
export interface FirstTracks {
  audio_language: string | null;
  subtitle_track: number | null;
  subtitle_language: string | null;
}

export function playVideo(url: string, resumePosition: number | null, tracks: FirstTracks) {
  return invoke<void>("play_video", { url, resumePosition, tracks });
}

/** makes the picture behind the page go away */
export function stopVideo() {
  return invoke<void>("stop_video").catch(logFailure);
}

export function setPaused(paused: boolean) {
  return invoke<void>("set_paused", { paused }).catch(logFailure);
}

export function seekTo(seconds: number) {
  return invoke<void>("seek_video", { seconds }).catch(logFailure);
}

export function setMpvOption(name: string, value: string | number) {
  return invoke<void>("set_player_option", { name, value: String(value) }).catch(logFailure);
}

/** null turns the kind of track off */
export function selectTrack(kind: "audio" | "subtitles", id: number | null) {
  return invoke<void>("select_track", { kind, id }).catch(logFailure);
}

/** loads a subtitle file and shows it */
export function addSubtitleFile(path: string) {
  return invoke<void>("add_subtitle_file", { path });
}

/** keeps the shown subtitles in time with the video, when they came from outside of it */
export function startSubtitleSync() {
  return invoke<void>("start_subtitle_sync").catch(logFailure);
}

export function stopSubtitleSync() {
  return invoke<void>("stop_subtitle_sync").catch(logFailure);
}

type MpvEventHandlers = { [Name in keyof MpvEvents]: (payload: MpvEvents[Name]) => void };

/** resolves with a function that stops listening */
export async function listenToMpv(handlers: MpvEventHandlers): Promise<() => void> {
  const names = Object.keys(handlers) as (keyof MpvEvents)[];
  const unlisten = await Promise.all(
    names.map((name) => listen(name, ({ payload }) => (handlers[name] as (payload: unknown) => void)(payload))),
  );
  return () => unlisten.forEach((stop) => stop());
}
