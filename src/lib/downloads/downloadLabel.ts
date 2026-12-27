import { connection } from "../offline/connection.svelte";
import type { Download } from "../types/downloads";
import { formatSpeed, formatTimeLeft } from "../utils/format";
import { episodeCode } from "../utils/media";
import type { DownloadGroup } from "./downloadGroups";

/** how much is there, from 0 to 1. all downloads count the same, since their sizes aren't known at first */
export function downloadedFraction(items: (Download | undefined)[]): number {
  if (items.length === 0) return 0;
  const sum = items.reduce((total, item) => total + (item?.size ? Math.min(1, item.downloaded / item.size) : 0), 0);
  return sum / items.length;
}

export function percent(items: (Download | undefined)[]): string {
  // it isn't done until it is
  return `${Math.min(99, Math.floor(downloadedFraction(items) * 100))}%`;
}

/** how the unfinished downloads of a title are doing. goes next to a ring that shows the percentage */
export function describeDownloads({ unfinished: items, all }: DownloadGroup): string {
  const [first] = items;
  if (!first) return "";
  const progress = describeProgress(items, all, false);
  if (first.media_type === "movie" || isWaitingForConnection(items)) return progress;
  const name = items.length > 1 ? `${items.length} to go` : episodeCode(first.season, first.episode);
  return `${name}, ${lowerFirst(progress)}`;
}

/** what is missing before the next episodes can be downloaded */
export function describeUnsourced([first, ...others]: Download[]): string {
  if (!first) return "";
  if (others.length > 0) return `${others.length + 1} episodes need a source`;
  return `${episodeCode(first.season, first.episode)} needs a source`;
}

/** true when nothing moves until the user tries again */
export function hasFailed(items: Download[]): boolean {
  return items.some(({ state }) => state === "failed") && !items.some(({ state }) => state === "queued");
}

/** percentages are of `all`, which can include finished ones */
export function describeProgress(items: Download[], all = items, withPercent = true): string {
  const running = items.filter(({ state }) => state === "queued");
  if (running.length === 0) {
    const failed = items.find(({ state }) => state === "failed");
    return failed ? describeError(failed.error ?? "") : `Paused at ${percent(all)}`;
  }
  if (isWaitingForConnection(items)) return "Waiting for a connection...";
  const active = running.filter((item) => item.active);
  if (active.length === 0) return "Waiting for its turn";
  const speed = active.reduce((sum, item) => sum + item.speed, 0);
  if (speed > 0) return [withPercent ? percent(all) : "", formatSpeed(speed), timeLeft(running, speed)].filter(Boolean).join(", ");
  if (active.every(({ peers }) => peers === 0)) return "Looking for peers";
  return active.some(({ size }) => size > 0) ? percent(all) : "Starting";
}

function isWaitingForConnection(items: Download[]): boolean {
  return connection.offline && items.some(({ state }) => state === "queued");
}

/** empty until all sizes are known */
function timeLeft(running: Download[], speed: number): string {
  if (running.some(({ size }) => size === 0)) return "";
  return formatTimeLeft(running.reduce((sum, { size, downloaded }) => sum + size - downloaded, 0) / speed);
}

function describeError(error: string): string {
  return /not enough space|no space left|os error (112|28)\b/i.test(error) ? "Your disk is full" : `Failed: ${error}`;
}

function lowerFirst(text: string): string {
  return text.charAt(0).toLowerCase() + text.slice(1);
}
