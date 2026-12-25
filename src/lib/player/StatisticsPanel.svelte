<script lang="ts">
  import { getVideoRenderer } from "../api/backend";
  import type { VideoRenderer } from "../types/backend";
  import { formatBytes, formatSpeed, plural } from "../utils/format";
  import { isLinux } from "../utils/platform";
  import type { Player } from "./player.svelte";
  import PlayerPanel from "./PlayerPanel.svelte";
  import SpeedGraph from "./SpeedGraph.svelte";
  import "../../styles/player/statistics-panel.css";

  let { player }: { player: Player } = $props();

  const { video, stream } = $derived(player);
  // the decoder can change with every file
  const RENDERER_INTERVAL_MS = 2000;

  let renderer = $state.raw<VideoRenderer | null>(null);

  const mini = $derived(player.window.mini);
  const stats = $derived(stream.stats);
  const speeds = $derived(stream.samples.map(({ down }) => down));
  const peak = $derived(Math.max(0, ...speeds));
  const average = $derived(speeds.reduce((sum, speed) => sum + speed, 0) / Math.max(1, speeds.length));
  const filePercent = $derived(stats?.file_size ? Math.floor((stats.file_bytes / stats.file_size) * 100) : 0);
  const buffered = $derived(
    video.bufferedAhead >= 60 ? `${(video.bufferedAhead / 60).toFixed(1)} min` : `${Math.round(video.bufferedAhead)}s`,
  );

  const facts = $derived.by<[string, string][]>(() => {
    if (!stats) return [];
    const peers: [string, string] = ["Peers", `${stats.peers} of ${stats.peers_seen}`];
    const bufferedAhead: [string, string] = ["Buffered ahead", buffered];
    const averageSpeed: [string, string] = ["Average speed", formatSpeed(average)];
    if (mini) return [["File downloaded", `${filePercent}%`], bufferedAhead, peers, averageSpeed];
    return [
      ["Downloaded", formatBytes(stats.downloaded_bytes)],
      ["Uploaded", formatBytes(stats.uploaded_bytes)],
      peers,
      bufferedAhead,
      ["Peak speed", formatSpeed(peak)],
      averageSpeed,
      ["Connecting", plural(stats.peers_connecting, "peer")],
      ["Piece size", formatBytes(stats.piece_size)],
    ];
  });

  const videoFacts = $derived.by<[string, string][]>(() => {
    if (!renderer || mini) return [];
    // drivers add the bus and instruction set after a slash
    const gpu = renderer.gpu?.split("/")[0]?.trim();
    return [
      ["Renderer", renderer.renderer],
      ["Decoder", renderer.hwdec ?? "Software"],
      ...(gpu ? [["Graphics card", gpu] as [string, string]] : []),
    ];
  });

  $effect(() => {
    if (!isLinux) return;
    const refresh = async () => (renderer = await getVideoRenderer().catch(() => null));
    refresh();
    const timer = setInterval(refresh, RENDERER_INTERVAL_MS);
    return () => clearInterval(timer);
  });
</script>

{#snippet factList(list: [string, string][])}
  <dl class="statistics-facts">
    {#each list as [name, value] (name)}
      <div><dt>{name}</dt><dd title={value}>{value}</dd></div>
    {/each}
  </dl>
{/snippet}

<PlayerPanel {player} label="Statistics" width="500px" nested>
  <div class="statistics">
    {#if stats}
      <SpeedGraph samples={stream.samples} />
      {#if !mini}
        <div class="statistics-file">
          <span>File downloaded, {formatBytes(stats.file_bytes)} of {formatBytes(stats.file_size)}</span>
          <strong>{filePercent}%</strong>
          <div style:--part="{filePercent}%"></div>
        </div>
      {/if}
      {@render factList(facts)}
    {:else}
      <p class="statistics-empty">
        {stream.active ? "Waiting for the torrent." : "This video doesn't come from a torrent, so there is little to show."}
      </p>
    {/if}
    {#if videoFacts.length > 0}{@render factList(videoFacts)}{/if}
  </div>
</PlayerPanel>
