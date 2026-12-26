import type { OnlineSubtitle, SubtitlePick } from "../types/backend";
import type { MpvTrack } from "../types/mpv";
import { findLanguage, type Language } from "../utils/languages";

export interface AudioChoice {
  track: MpvTrack;
  language: Language | null;
  name: string;
  /** the format, or whatever tells tracks of one language apart */
  detail: string;
}

/** sdh also describes sounds, forced only translates foreign parts */
export type SubtitleKind = "SDH" | "Forced";

/** something to pick from the subtitle list, loaded or not */
export interface SubtitleChoice {
  /** "track:<id>" for tracks mpv lists, or where the subtitles come from */
  id: string;
  /** set when it is part of the video */
  track: MpvTrack | null;
  /** set when it can be found again in another episode */
  online: OnlineSubtitle | null;
  language: Language | null;
  /** where it comes from. the language itself when it is simply part of the video */
  label: string;
  kind: SubtitleKind | null;
  tooltip: string | undefined;
}

export interface SubtitleGroup {
  key: string;
  language: Language | null;
  choices: SubtitleChoice[];
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

export function audioChoices(tracks: MpvTrack[]): AudioChoice[] {
  const languages = tracks.map(({ lang }) => findLanguage(lang));
  return tracks.map((track, index) => {
    const language = languages[index]!;
    const format = channelName(track.demux_channels);
    const ambiguous = languages.filter((other) => other?.code === language?.code).length > 1;
    return {
      track,
      language,
      name: language?.name ?? (track.title || `Track ${index + 1}`),
      detail: (ambiguous && language && track.title) || format || (language ? track.title : ""),
    };
  });
}

/** "5.1(side)" -> "5.1" */
function channelName(channels: string | null | undefined): string {
  if (!channels) return "";
  if (/^(stereo|mono)$/i.test(channels)) return channels[0]!.toUpperCase() + channels.slice(1).toLowerCase();
  return channels.match(/^\d+\.\d+/)?.[0] ?? "";
}

export function trackSubtitle(track: MpvTrack): SubtitleChoice {
  const language = findLanguage(track.lang);
  const loadedByHand = track.external && track.external_filename;
  return {
    id: `track:${track.id}`,
    track,
    online: null,
    language,
    label: loadedByHand ? fileName(track.external_filename!) : embeddedLabel(track, language),
    kind: loadedByHand ? null : embeddedKind(track),
    tooltip: track.title || undefined,
  };
}

const HARD_OF_HEARING = /\bsdh\b|\bcc\b|hearing/i;

function embeddedKind({ title, forced }: MpvTrack): SubtitleKind | null {
  if (HARD_OF_HEARING.test(title)) return "SDH";
  return forced || /\bforced\b/i.test(title) ? "Forced" : null;
}

function embeddedLabel(track: MpvTrack, language: Language | null): string {
  const { id, title } = track;
  const name = language?.name ?? `Track ${id}`;
  if (embeddedKind(track)) return name;
  // many files just repeat the language here
  const says = title.trim().toLowerCase();
  const saysNothing = !says || says === "full" || says === language?.name.toLowerCase() || findLanguage(says);
  return saysNothing ? name : title;
}

export function packSubtitle(path: string): SubtitleChoice {
  return { id: path, track: null, online: null, language: null, label: "Subtitle pack", kind: null, tooltip: fileName(path) };
}

export function onlineSubtitle(subtitle: OnlineSubtitle): SubtitleChoice {
  return {
    id: subtitle.url,
    track: null,
    online: subtitle,
    language: findLanguage(subtitle.lang) ?? findLanguage(subtitle.language),
    label: subtitle.source,
    kind: subtitle.is_forced ? "Forced" : subtitle.is_hearing_impaired ? "SDH" : null,
    tooltip: subtitle.release_name ?? undefined,
  };
}

/** what others made of subtitles, or empty */
export function describePopularity({ rating, votes, downloads }: OnlineSubtitle): string {
  const count = (amount: number, unit: string) => `${amount.toLocaleString("en-US")} ${unit}${amount === 1 ? "" : "s"}`;
  const voters = votes ? ` from ${count(votes, "vote")}` : "";
  return [
    rating ? `Rated ${rating.toFixed(1)} out of 10${voters}` : "",
    downloads ? count(downloads, "download") : "",
  ].filter(Boolean).join(", ");
}

const shortNumber = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 });

/** 12939 -> "12.9K" */
export function shortCount(amount: number): string {
  return shortNumber.format(amount);
}

/** what to look for in other episodes after `choice` was picked from `choices` */
export function describePick(choice: SubtitleChoice, choices: SubtitleChoice[]): SubtitlePick | null {
  if (!choice.online || !choice.language) return null;
  const pick = { language: choice.language.code, source: choice.online.source, kind: choice.kind, position: 0 };
  return { ...pick, position: Math.max(0, likePick(pick, choices).findIndex(({ id }) => id === choice.id)) };
}

/** the choice in the place of an earlier pick, or the last one like it when there are fewer */
export function findPick(pick: SubtitlePick, shown: SubtitleChoice[], all: SubtitleChoice[]): SubtitleChoice | null {
  return likePick(pick, shown)[pick.position] ?? likePick(pick, all).slice(0, pick.position + 1).at(-1) ?? null;
}

/** those from the same site, of the same kind if there are any */
function likePick({ language, source, kind }: SubtitlePick, choices: SubtitleChoice[]): SubtitleChoice[] {
  const fromSource = choices.filter((choice) => choice.online?.source === source && choice.language?.code === language);
  const sameKind = fromSource.filter((choice) => choice.kind === kind);
  return sameKind.length ? sameKind : fromSource;
}

/** languages in alphabetical order. what has none comes first and stays on its own */
export function groupByLanguage(choices: SubtitleChoice[]): SubtitleGroup[] {
  const groups = new Map<string, SubtitleGroup>();
  for (const choice of choices) {
    const key = choice.language?.code ?? choice.id;
    const group = groups.get(key) ?? { key, language: choice.language, choices: [] };
    group.choices.push(choice);
    groups.set(key, group);
  }
  return [...groups.values()]
    .map((group) => ({ ...group, choices: numberRepeats(group.choices) }))
    .toSorted((a, b) => (a.language?.name ?? "").localeCompare(b.language?.name ?? ""));
}

/** "Subs", "Subs" -> "Subs", "Subs 2" */
function numberRepeats(choices: SubtitleChoice[]): SubtitleChoice[] {
  const seen = new Map<string, number>();
  return choices.map((choice) => {
    const key = `${choice.label} ${choice.kind}`;
    const count = (seen.get(key) ?? 0) + 1;
    seen.set(key, count);
    return count === 1 ? choice : { ...choice, label: `${choice.label} ${count}` };
  });
}

export function isSameLanguage(a: Language | null, b: Language | null): boolean {
  return a !== null && b !== null && a.code.split("-")[0] === b.code.split("-")[0];
}
