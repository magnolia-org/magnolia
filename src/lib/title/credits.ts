import type { CreditEntry, Credits, Episode, MediaDetails } from "../types/tmdb";

export interface CreditedPerson {
  id: number;
  name: string;
  photo: string | null;
  /** the characters they play or the jobs they did */
  role: string;
  episodeCount: number;
}

export interface TitleCredits {
  cast: CreditedPerson[];
  crew: CreditedPerson[];
}

const MAX_CAST = 30;
const MAX_CREW = 24;

// crew is listed by the first tier any of their jobs belongs to
const JOB_TIERS = [
  ["Creator"],
  ["Director", "Screenplay", "Writer", "Teleplay", "Story", "Novel", "Characters"],
  ["Original Music Composer", "Music", "Director of Photography"],
  ["Producer", "Executive Producer", "Editor"],
];

function jobTier(job: string): number {
  const tier = JOB_TIERS.findIndex((jobs) => jobs.includes(job));
  return tier < 0 ? JOB_TIERS.length : tier;
}

function toPerson(entry: CreditEntry, role: string): CreditedPerson {
  return {
    id: entry.id,
    name: entry.name,
    photo: entry.profile_path ?? null,
    role,
    episodeCount: entry.total_episode_count ?? entry.episode_count ?? 0,
  };
}

function characters(entry: CreditEntry): string {
  if (!entry.roles) return entry.character ?? "";
  return entry.roles.map((role) => role.character).filter(Boolean).slice(0, 2).join(" / ");
}

export function titleCredits(details: MediaDetails): TitleCredits {
  const source = details.aggregate_credits ?? details.credits;
  const cast = (source?.cast ?? []).slice(0, MAX_CAST).map((entry) => toPerson(entry, characters(entry)));
  return { cast, crew: crewByImportance(details.created_by ?? [], source?.crew ?? []) };
}

/** the credits of just the people that `titleCredits` lists */
export function shownCredits(details: MediaDetails): Credits {
  const source = details.aggregate_credits ?? details.credits;
  const { cast, crew } = titleCredits(details);
  const only = (entries: CreditEntry[] = [], shown: CreditedPerson[]) => {
    const ids = new Set(shown.map(({ id }) => id));
    return entries.filter(({ id }) => ids.has(id));
  };
  return { cast: only(source?.cast, cast), crew: only(source?.crew, crew) };
}

function crewByImportance(creators: CreditEntry[], crew: CreditEntry[]): CreditedPerson[] {
  // the same person appears once per job, so collect all of their jobs first
  const byId = new Map<number, { entry: CreditEntry; jobs: Set<string> }>();
  const addJobs = (entry: CreditEntry, jobs: string[]) => {
    const known = byId.get(entry.id) ?? { entry, jobs: new Set<string>() };
    jobs.forEach((job) => known.jobs.add(job));
    byId.set(entry.id, known);
  };
  for (const entry of crew) addJobs(entry, entry.jobs?.map(({ job }) => job) ?? [entry.job ?? ""]);
  for (const entry of creators) addJobs(entry, ["Creator"]);

  return [...byId.values()]
    .map(({ entry, jobs }) => {
      const sorted = [...jobs].filter(Boolean).sort((a, b) => jobTier(a) - jobTier(b));
      return { person: toPerson(entry, sorted.slice(0, 2).join(", ")), tier: jobTier(sorted[0] ?? ""), entry };
    })
    .sort((a, b) =>
      a.tier - b.tier ||
      b.person.episodeCount - a.person.episodeCount ||
      (b.entry.popularity ?? 0) - (a.entry.popularity ?? 0))
    .slice(0, MAX_CREW)
    .map(({ person }) => person);
}

export function episodeCredits(episode: Episode): { label: string; names: string }[] {
  const namesFor = (job: string) =>
    [...new Set((episode.crew ?? []).filter((person) => person.job === job).map((person) => person.name))].join(", ");
  return [
    { label: "Directed by", names: namesFor("Director") },
    { label: "Written by", names: namesFor("Writer") },
  ].filter((credit) => credit.names);
}
