<script lang="ts">
  import type { PlaybackLoading } from "../types/player";
  import { pushEscapeHandler } from "../utils/escapeStack";
  import HeroScreen from "./HeroScreen.svelte";
  import { playback } from "./playbackSession.svelte";

  /** for titles played from a list. an open title page shows its own loading */
  let { loading }: { loading: PlaybackLoading } = $props();

  $effect(() => pushEscapeHandler(() => playback.close()));
</script>

<HeroScreen target={loading} label="Play" {loading} onplay={() => playback.close()} onback={() => playback.close()} />
