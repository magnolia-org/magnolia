import { settings } from "../stores/settingsStore.svelte";
import type { EpisodeGuide } from "./episodeGuide.svelte";
import type { VideoState } from "./videoState.svelte";

export const SKIP_PROMPT_MS = 8000;
export const NEXT_EPISODE_MS = 10_000;
// a short chapter this close to the end is credits, whatever it is called
const ENDING_START = 0.85;
// less than this after the outro is only its last frames
const MIN_SCENE_S = 5;

/** a part of the video that can be skipped */
interface SkippablePart {
  title: string;
  start: number;
  end: number;
}

/** offers to skip an opening or outro, and to move on once the outro starts */
export class ChapterPrompts {
  /** the prompt shows by itself for a while, later only together with the controls */
  countingDown = $state(false);
  /** the user closed the next episode card, which leaves only its buttons */
  cardClosed = $state(false);
  /** the pointer rests on the prompt, so it stays for now */
  held = $state(false);

  #video: VideoState;
  #guide: EpisodeGuide;

  /** the credits that play right now. ones split into several chapters count as one */
  readonly #outro = $derived.by((): SkippablePart | null => {
    const { chapter, chapters, duration } = this.#video;
    if (!chapter || !duration) return null;
    if (!chapters.some(({ ending }) => ending)) {
      const isOutro = chapter === chapters.at(-1) && chapter.start >= duration * ENDING_START;
      return isOutro ? { title: "outro", start: chapter.start, end: duration } : null;
    }
    if (!chapter.ending) return null;
    const index = chapters.indexOf(chapter);
    const before = chapters.slice(0, index).findLastIndex(({ ending }) => !ending);
    const after = chapters.slice(index).find(({ ending }) => !ending);
    return { title: "outro", start: chapters[before + 1]!.start, end: after?.start ?? duration };
  });
  readonly skippable = $derived.by((): SkippablePart | null => {
    if (!settings.values.show_skip_prompts) return null;
    const { chapter, duration } = this.#video;
    // with nothing after it there is only the next episode to go to
    if (this.#outro) return duration - this.#outro.end >= MIN_SCENE_S ? this.#outro : null;
    return chapter?.skippable ? chapter : null;
  });
  readonly nextEpisode = $derived.by(() => (this.#outro ? this.#guide.next : null));

  constructor(video: VideoState, guide: EpisodeGuide) {
    this.#video = video;
    this.#guide = guide;
    const start = $derived((this.nextEpisode ? this.#outro : this.skippable)?.start);
    const duration = $derived(this.nextEpisode ? NEXT_EPISODE_MS : SKIP_PROMPT_MS);
    $effect(() => {
      if (start === undefined) return;
      this.countingDown = true;
      return () => {
        this.countingDown = false;
        this.cardClosed = false;
      };
    });
    $effect(() => {
      if (!this.countingDown || this.held) return;
      const timer = setTimeout(() => (this.countingDown = false), duration);
      return () => clearTimeout(timer);
    });
  }

  skip() {
    if (this.skippable) this.#video.seek(this.skippable.end);
  }

  closeCard() {
    this.countingDown = false;
    this.cardClosed = true;
  }
}
