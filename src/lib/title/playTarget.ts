import type { ResumeTarget } from "../types/backend";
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
  return title.watched ? FIRST_EPISODE : resumeEpisode(title.resume);
}

/** what the main play button says */
export function mainFace(title: TitleState): PlayFace {
  const isMovie = title.mediaType === "movie";
  const { season, episode } = mainTarget(title);
  const place = isMovie ? "" : episodeCode(season, episodeNumberLabel(season, episode, title.groups));
  if (title.watched) return { label: "Watch again", detail: isMovie ? "From the start" : place, icon: "ri-repeat-line" };

  const timestamp = title.resume?.timestamp ?? 0;
  if (timestamp <= MIN_RESUME_SECONDS) return { label: "Play", detail: place };
  const progress = isMovie ? title.titleProgress : title.episodeProgress(season, episode);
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
