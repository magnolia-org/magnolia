import { settings } from "../stores/settingsStore.svelte";
import type { EpisodeGuide } from "./episodeGuide.svelte";
import type { VideoState } from "./videoState.svelte";

export const SKIP_PROMPT_MS = 8000;
// a short chapter this close to the end is credits, whatever it is called
const ENDING_START = 0.85;

/** offers to skip an opening, and to move on once the credits start */
export class ChapterPrompts {
  /** the skip button shows by itself for a while, later only together with the controls */
  countingDown = $state(false);

  #video: VideoState;
  #guide: EpisodeGuide;

  readonly skippable = $derived.by(() => {
    const { chapter } = this.#video;
    return settings.values.show_skip_prompts && chapter?.skippable ? chapter : null;
  });
  readonly inCredits = $derived.by(() => {
    const { chapter, chapters, duration } = this.#video;
    if (!chapter || !duration) return false;
    return chapter.ending || (chapter === chapters.at(-1) && chapter.start >= duration * ENDING_START);
  });
  readonly nextEpisode = $derived.by(() => (this.inCredits ? this.#guide.next : null));

  constructor(video: VideoState, guide: EpisodeGuide) {
    this.#video = video;
    this.#guide = guide;
    const chapterStart = $derived(this.skippable?.start);
    $effect(() => {
      if (chapterStart === undefined) return;
      this.countingDown = true;
      const timer = setTimeout(() => (this.countingDown = false), SKIP_PROMPT_MS);
      return () => {
        clearTimeout(timer);
        this.countingDown = false;
      };
    });
  }

  skip() {
    if (this.skippable) this.#video.seek(this.skippable.end);
  }
}
