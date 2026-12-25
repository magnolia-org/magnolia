<script lang="ts">
  import type { Snippet } from "svelte";
  import { fade } from "svelte/transition";
  import { getCorsImageUrl, getSeasonDetails } from "../api/tmdb";
  import { trackLoadingPose } from "../title/loadingPose";
  import TitleHero from "../title/TitleHero.svelte";
  import type { PlaybackLoading, PlaybackTarget } from "../types/player";
  import { extractGroundColor } from "../utils/colorUtils";
  import { episodeCode } from "../utils/media";
  import "../../styles/ui/base.css";
  import "../../styles/title/title-page.css";
  import "../../styles/title/loading-pose.css";

  interface Props {
    target: PlaybackTarget;
    /** what the main button says once nothing loads */
    label: string;
    loading?: PlaybackLoading | null;
    note?: string;
    onplay: () => void;
    onback: () => void;
    children?: Snippet;
  }

  /** the title's artwork across the whole window, in the pose the title page takes while it loads */
  let { target, label, loading = null, note, onplay, onback, children }: Props = $props();

  const DEFAULT_GROUND_COLOR = "#1a1a1a";

  const { media, mediaType, season, episode } = $derived(target);
  const artwork = $derived(getCorsImageUrl(media.backdrop_path, "w300"));
  let groundColor = $state(DEFAULT_GROUND_COLOR);
  let nowPlaying = $state("");

  $effect(() => {
    if (artwork) extractGroundColor(artwork).then((color) => (groundColor = color ?? DEFAULT_GROUND_COLOR), () => {});
  });
  $effect(() => {
    describeEpisode(media.id, season, episode).then((text) => (nowPlaying = text));
  });

  async function describeEpisode(id: number, season: number | null, episode: number | null): Promise<string> {
    if (!season || !episode) return "";
    const details = await getSeasonDetails(id, season).catch(() => null);
    const name = details?.episodes?.find(({ episode_number }) => episode_number === episode)?.name ?? "";
    return `${episodeCode(season, episode)} ${name}`;
  }
</script>

<div
  class={[
    "title-page app-surface loading-pose skip-motion",
    { failed: loading?.stage === "error", "playing-elsewhere": !loading },
  ]}
  style:--ground={groundColor}
  transition:fade={{ duration: 300 }}
  {@attach trackLoadingPose}
>
  <TitleHero {media} {mediaType} ready face={{ label }} {loading} {nowPlaying} {note} {onplay} {onback} {children} />
</div>
