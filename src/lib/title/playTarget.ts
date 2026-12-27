import { connection } from "../offline/connection.svelte";
import { nextDownload } from "../offline/nextDownload";
import type { ResumeTarget, WatchProgressEntry } from "../types/backend";
import type { PlayFace } from "../ui/PlayButton.svelte";
import { formatTime, formatTimeLeft } from "../utils/format";
import { episodeCode } from "../utils/media";
import { episodeNumberLabel, secondsLeft, watchedFraction, type ListedEpisode } from "./episodes";
import type { TitleState } from "./titleState.svelte";

/** season and episode are 0 for movies, which is how the backend saves them */
export interface EpisodeTarget {
  season: number;
  episode: number;
}

export const MOVIE_TARGET: EpisodeTarget = { season: 0, episode: 0 };
const FIRST_EPISODE: EpisodeTarget = { season: 1, episode: 1 };
// a position this early is not worth offering
const MIN_RESUME_SECONDS = 60;

/** the episode to resume, or the first one when there is none */
export function resumeEpisode(resume: ResumeTarget | null): EpisodeTarget {
  if (!resume?.season || !resume.episode) return FIRST_EPISODE;
  return { season: resume.season, episode: resume.episode };
}

/** what the main play button starts */
export function mainTarget(title: TitleState): EpisodeTarget {
  if (title.mediaType === "movie") return MOVIE_TARGET;
  const downloaded = connection.offline && nextDownload(title.media.id, title.mediaType);
  if (downloaded) return { season: downloaded.season, episode: downloaded.episode };
  return title.watched ? FIRST_EPISODE : resumeEpisode(title.resume);
}

/** what the main play button says */
export function mainFace(title: TitleState): PlayFace {
  const { season, episode } = mainTarget(title);
  const timestamp = title.resume?.timestamp ?? 0;
  if (title.mediaType === "movie") return playFace(title.titleProgress, "", title.watched, timestamp);
  const place = episodeCode(season, episodeNumberLabel(season, episode, title.groups));
  const progress = title.episodeProgress(season, episode);
  if (connection.offline) return playFace(progress, place);
  return playFace(progress, place, title.watched, timestamp);
}

/** what a button says that plays a movie or an episode. `place` is the episode's, like "S1 E4" */
export function playFace(
  progress: WatchProgressEntry | undefined,
  place: string,
  watched = Boolean(progress?.watched),
  timestamp = progress?.currentTimestamp ?? 0,
): PlayFace {
  if (watched) return { label: "Watch again", detail: place || "From the start", icon: "ri-repeat-line" };
  if (timestamp <= MIN_RESUME_SECONDS) return { label: "Play", detail: place };
  const left = secondsLeft(progress);
  const position = left > 0 ? formatTimeLeft(left) : `from ${formatTime(timestamp)}`;
  return {
    label: "Resume",
    detail: place ? `${place}, ${position}` : position,
    progress: watchedFraction(progress),
  };
}

export function episodeFace(title: TitleState, { season, number }: ListedEpisode): PlayFace {
  const progress = title.episodeProgress(season, number);
  if (progress?.watched) return { label: "Watch again", icon: "ri-repeat-line" };
  const fraction = watchedFraction(progress);
  if (fraction === 0) return { label: "Play" };
  return { label: "Resume", detail: formatTimeLeft(secondsLeft(progress)), progress: fraction };
}
