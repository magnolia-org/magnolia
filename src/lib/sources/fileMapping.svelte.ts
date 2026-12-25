import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { parseReleaseTitle } from "../api/backend";
import type { EpisodeTarget } from "../title/playTarget";
import type { TitleState } from "../title/titleState.svelte";
import type { MediaFile } from "../types/backend";

export interface FileAssignment extends EpisodeTarget {
  file: MediaFile;
}

/** which file of a torrent holds which episode */
export class FileMapping {
  readonly files: MediaFile[];
  readonly episodes = new SvelteMap<MediaFile, EpisodeTarget>();
  readonly selected = new SvelteSet<MediaFile>();
  readonly #title: TitleState;
  /** where a shift click selects from */
  #anchor = 0;

  constructor(title: TitleState, files: MediaFile[]) {
    this.#title = title;
    this.files = files.toSorted((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" }));
  }

  /** fills in every episode the file names give away */
  async matchByName(fallbackSeason: number) {
    const releases = await Promise.all(this.files.map(({ name }) => parseReleaseTitle(name).catch(() => null)));
    this.files.forEach((file, index) => {
      const release = releases[index];
      const target = { season: release?.season ?? fallbackSeason, episode: release?.episode ?? 0 };
      if (this.#exists(target) && !this.fileOf(target)) this.episodes.set(file, target);
    });
  }

  assignments(): FileAssignment[] {
    return [...this.episodes].map(([file, target]) => ({ file, ...target }));
  }

  fileOf({ season, episode }: EpisodeTarget): MediaFile | undefined {
    return this.assignments().find((other) => other.season === season && other.episode === episode)?.file;
  }

  toggle(index: number, extend: boolean) {
    const file = this.files[index]!;
    if (extend) {
      const [from, to] = [this.#anchor, index].toSorted((a, b) => a - b) as [number, number];
      for (const between of this.files.slice(from, to + 1)) this.selected.add(between);
      return;
    }
    this.#anchor = index;
    if (!this.selected.delete(file)) this.selected.add(file);
  }

  /** gives the selected files this episode and the ones after it, in order */
  assignSelected(first: EpisodeTarget) {
    let target: EpisodeTarget | null = first;
    for (const file of this.files.filter((candidate) => this.selected.has(candidate))) {
      this.episodes.delete(file);
      if (!target) continue;
      const previousFile = this.fileOf(target);
      if (previousFile) this.episodes.delete(previousFile);
      this.episodes.set(file, target);
      target = this.#after(target);
    }
  }

  unassign(file: MediaFile) {
    this.episodes.delete(file);
  }

  clear() {
    this.episodes.clear();
    this.selected.clear();
  }

  #exists({ season, episode }: EpisodeTarget): boolean {
    return episode > 0 && episode <= this.episodeCount(season);
  }

  episodeCount(season: number): number {
    const summary = this.#title.details?.seasons?.find(({ season_number }) => season_number === season);
    return this.#title.seasons[season]?.episodes.length ?? summary?.episode_count ?? 0;
  }

  #after({ season, episode }: EpisodeTarget): EpisodeTarget | null {
    return [{ season, episode: episode + 1 }, { season: season + 1, episode: 1 }].find((next) => this.#exists(next)) ?? null;
  }
}
