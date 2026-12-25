<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { cubicIn } from "svelte/easing";
  import { prefersReducedMotion } from "svelte/motion";
  import { fade, scale } from "svelte/transition";
  import type { PlayerRequest } from "../types/player";
  import Button from "../ui/Button.svelte";
  import PlayPauseIcon from "../ui/PlayPauseIcon.svelte";
  import Problem from "../ui/Problem.svelte";
  import { pushEscapeHandler } from "../utils/escapeStack";
  import { episodeCode, mediaTitle } from "../utils/media";
  import ChaptersPanel from "./ChaptersPanel.svelte";
  import ChapterPrompt from "./ChapterPrompt.svelte";
  import EpisodesPanel from "./EpisodesPanel.svelte";
  import HeroScreen from "./HeroScreen.svelte";
  import { playback } from "./playbackSession.svelte";
  import { Player } from "./player.svelte";
  import PlayerControls from "./PlayerControls.svelte";
  import { handlePlayerKey } from "./playerShortcuts";
  import SettingsPanel from "./SettingsPanel.svelte";
  import { ShortcutFlash } from "./shortcutFlash.svelte";
  import StatisticsPanel from "./StatisticsPanel.svelte";
  import SubtitleStylePanel from "./SubtitleStylePanel.svelte";
  import TracksPanel from "./TracksPanel.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/player/video-player.css";

  /** a new request mounts a new player, so this never changes */
  let { request }: { request: PlayerRequest } = $props();

  // a seek inside the cache takes a frame or two, which is not worth a spinner
  const STALL_DELAY_MS = 280;

  const player = untrack(() => new Player(request));
  const flash = new ShortcutFlash();
  const { video, controls, guide, external } = player;

  // mounted already while the loading screen covers it
  const covered = $derived(playback.loading !== null);
  const mini = $derived(player.window.mini);
  // a list of one, so a leaving message keeps its content and fades out by itself
  const flashes = $derived(flash.current && !mini ? [flash.current] : []);
  const flashScale = $derived(prefersReducedMotion.current ? 1 : 0.8);
  const showControls = $derived(controls.visible);
  const episode = $derived.by(() => {
    const { seasonNum, episodeNum } = request;
    if (seasonNum === null || episodeNum === null) return "";
    return `${episodeCode(seasonNum, guide.current?.numberLabel ?? episodeNum)} ${guide.current?.name ?? ""}`;
  });

  onMount(() => {
    player.start();
    return () => {
      player.stop();
      playback.hidesWindowFrame = false;
    };
  });

  $effect(() => {
    playback.hidesWindowFrame = !covered && !external.active && (mini || !showControls);
  });

  $effect(() => {
    if (player.panel) return pushEscapeHandler(() => player.leavePanel());
  });

  function handleVideoClick() {
    if (player.panel) player.panel = null;
    else video.togglePause();
  }
</script>

<svelte:window onkeydown={(event) => !covered && handlePlayerKey(event, player, flash)} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={["video-player app-surface", { covered, mini, fullscreen: player.window.fullscreen, idle: !showControls }]}
  inert={covered}
  onpointermove={() => controls.show()}
  onpointerleave={() => mini && controls.hide()}
>
  <!-- mpv draws below the window's transparent page, so there is only a surface to click here -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div class="player-surface" onclick={handleVideoClick}></div>

  <div class="player-shade" aria-hidden="true"></div>

  {#if mini}
    <div class="player-grip" data-tauri-drag-region title="Drag to move"></div>
  {:else}
    <header class="player-heading">
      <Button kind="solid" icon="ri-arrow-left-line" label="Back" onclick={() => playback.close()} />
      <div>
        <h2>{mediaTitle(request.metadata) || request.title}</h2>
        {#if episode}<p>{episode}</p>{/if}
      </div>
    </header>
  {/if}

  {#if video.stalled}
    <div
      class="player-spinner"
      role="status"
      aria-label="Buffering"
      in:fade={{ delay: STALL_DELAY_MS, duration: 160 }}
      out:fade={{ duration: 120 }}
    ></div>
  {/if}

  {#each flashes as { kind, icon, text, side, nudge } (kind)}
    <div
      class={["player-flash", side, { "icon-only": !text }]}
      role="status"
      in:scale={{ start: flashScale, duration: 140 }}
      out:scale={{ start: flashScale, duration: 200, easing: cubicIn }}
    >
      {#if typeof icon === "string"}
        {#key flash.presses}<i class={[icon, nudge && `nudge-${nudge}`]} aria-hidden="true"></i>{/key}{text}
      {:else}
        <PlayPauseIcon shape={icon.shape} morphIn />
      {/if}
    </div>
  {/each}

  {#if !player.panel}<ChapterPrompt {player} />{/if}
  <PlayerControls {player} />

  {#if player.panel === "tracks"}
    <TracksPanel {player} />
  {:else if player.panel === "subtitleStyle"}
    <SubtitleStylePanel {player} />
  {:else if player.panel === "episodes"}
    <EpisodesPanel {player} />
  {:else if player.panel === "chapters"}
    <ChaptersPanel {player} />
  {:else if player.panel === "settings"}
    <SettingsPanel {player} />
  {:else if player.panel === "statistics"}
    <StatisticsPanel {player} />
  {/if}

  {#if external.problem}
    <div class="player-problem"><Problem text={external.problem} ondismiss={() => (external.problem = null)} /></div>
  {/if}

  {#if external.active}
    <HeroScreen
      target={{ media: request.metadata, mediaType: request.mediaType, season: request.seasonNum, episode: request.episodeNum }}
      label="Play here instead"
      note="Playing in your external player."
      onplay={() => player.returnFromExternal()}
      onback={() => playback.close()}
    >
      {#if guide.next}
        <Button size="large" icon="ri-arrow-right-line" onclick={() => player.playNext()}>Next episode</Button>
      {/if}
    </HeroScreen>
  {/if}
</div>
