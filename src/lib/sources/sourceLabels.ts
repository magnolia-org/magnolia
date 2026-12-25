import type { EpisodeTarget } from "../title/playTarget";
import type { ListedEpisode } from "../title/episodes";
import type { TitleState } from "../title/titleState.svelte";
import type { ReleaseInfo, TorrentResult } from "../types/search";
import { plural } from "../utils/format";
import { episodeCode } from "../utils/media";

export interface SourceHeading {
  /** what is inside, like "Season 1" */
  name: string;
  /** more on that, like "all 9 episodes" */
  detail: string;
}

export interface SourceSpec {
  icon: string;
  text: string;
  title?: string;
}

const SOURCE_NAMES: Record<string, string> = { BluRay: "Blu-ray", Remux: "Blu-ray remux", REMUX: "Blu-ray remux" };
const VIDEO_NAMES: Record<string, string> = { HEVC: "H.265", AVC: "H.264" };
const AUDIO_NAMES: Record<string, string> = { DD: "Dolby Digital", "DD+": "Dolby Digital+", DDP: "Dolby Digital+" };
const SUBTITLE_SPECS: Record<NonNullable<ReleaseInfo["subtitles"]>, Omit<SourceSpec, "icon">> = {
  english: { text: "English" },
  multi: { text: "Multiple" },
  hardcoded: { text: "Burned in", title: "These subtitles are part of the picture and can't be turned off" },
  foreign: { text: "Not in English", title: "Has subtitles, but none in English" },
  none: { text: "No subtitles", title: "A raw release" },
};
const DAY_SECONDS = 86_400;

export function hdrLabel(hdr: string[] | undefined): string {
  const best = hdr?.[0] ?? "";
  return best === "DV" ? "Dolby Vision" : best;
}

export function sourceHeading(result: TorrentResult, title: TitleState, target: EpisodeTarget): SourceHeading {
  if (title.mediaType === "movie") return { name: pictureSource(result) || "Unknown release", detail: "" };

  const season = result.season ?? target.season;
  const { episode, episode_end: episodeEnd, season_end: seasonEnd } = result;
  switch (result.scope) {
    case "season":
      return { name: `Season ${season}`, detail: allEpisodes(title, season, season) };
    case "seasons": {
      const last = seasonEnd ?? season;
      const joint = last === season + 1 ? "and" : "to";
      return { name: `Seasons ${season} ${joint} ${last}`, detail: allEpisodes(title, season, last) };
    }
    case "complete":
      return { name: "Complete series", detail: allEpisodes(title, 1, title.seasonNumbers.at(-1) ?? 1) };
    case "episodes": {
      const count = (episodeEnd ?? 0) - (episode ?? 0) + 1;
      const total = episodesOf(title, season).length;
      return {
        name: `Episodes ${episode} to ${episodeEnd}`,
        // anime counts through every season, where "of" the season would be wrong
        detail: count > 0 && (episodeEnd ?? 0) <= total ? `${count} of ${total}` : "",
      };
    }
    case "episode": {
      // releases may number the wanted episode their own way
      const { season: shownSeason, episode: number } =
        result.match_kind === "exact" ? target : { season, episode: episode ?? 0 };
      const listed = episodesOf(title, shownSeason).find((candidate) => candidate.number === number);
      return { name: listed?.name ?? `Episode ${number}`, detail: episodeCode(shownSeason, listed?.numberLabel ?? number) };
    }
    default:
      return { name: result.title, detail: "" };
  }
}

export function sourceSpecs(result: TorrentResult, isMovie: boolean): SourceSpec[] {
  const { video_codec: codec, bit_depth: bitDepth, subtitles } = result;
  // a movie's heading says where the picture is from already
  const origin = isMovie ? (result.service ?? "") : pictureSource(result);
  const video = [VIDEO_NAMES[codec ?? ""] ?? codec, bitDepth && bitDepth > 8 ? `${bitDepth}-bit` : ""];
  return [
    { icon: "ri-global-line", text: origin },
    { icon: "ri-volume-up-line", text: audioText(result), title: result.languages?.join(", ") },
    { icon: "ri-film-line", text: video.filter(Boolean).join(" ") },
    ...(subtitles ? [{ icon: "ri-closed-captioning-line", ...SUBTITLE_SPECS[subtitles] }] : []),
  ].filter(({ text }) => text);
}

/** short notes that set a release apart */
export function sourceMarks(result: TorrentResult): string[] {
  return [
    ...(result.editions ?? []),
    ...(result.low_quality ? ["Cam rip"] : []),
    ...(result.upscaled ? ["Upscaled"] : []),
  ];
}

/** where a torrent was found, for its tooltip */
export function sourceOrigin(result: TorrentResult): string {
  const trackers = result.providers?.length ? result.providers : [result.provider];
  const { uploaded } = result;
  return [
    result.title,
    `Found on ${trackers.join(", ")}`,
    uploaded ? `Uploaded ${daysAgo(Math.floor((Date.now() / 1000 - uploaded) / DAY_SECONDS))}` : "",
  ]
    .filter(Boolean)
    .join("\n");
}

function pictureSource({ service, source }: TorrentResult): string {
  return [service, SOURCE_NAMES[source ?? ""] ?? source].filter(Boolean).join(" ");
}

function audioText(result: TorrentResult): string {
  const codec = result.audio_codec ?? "";
  const channels = result.audio_channels === "2.0" ? "stereo" : result.audio_channels;
  const sound = [result.atmos ? "Dolby Atmos" : (AUDIO_NAMES[codec] ?? codec), channels].filter(Boolean).join(" ");
  const language = result.dual_audio ? "dual audio" : result.multi_audio ? "multi audio" : result.dubbed ? "dubbed" : "";
  const text = [sound, language].filter(Boolean).join(", ");
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function episodesOf(title: TitleState, season: number): ListedEpisode[] {
  return title.episodesBySeason.get(season) ?? [];
}

function allEpisodes(title: TitleState, first: number, last: number): string {
  const count = title.seasonNumbers
    .filter((season) => season >= first && season <= last)
    .reduce((sum, season) => sum + episodesOf(title, season).length, 0);
  return count > 0 ? `all ${plural(count, "episode")}` : "";
}

function daysAgo(days: number): string {
  if (days < 1) return "today";
  if (days < 30) return `${plural(days, "day")} ago`;
  if (days < 365) return `${plural(Math.floor(days / 30), "month")} ago`;
  return `${plural(Math.floor(days / 365), "year")} ago`;
}
