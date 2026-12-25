<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { WindowState } from "./windowState.svelte";
  import "../../styles/window-resize-handles.css";

  // linux windows without decorations have no edges to drag, so the page brings its own
  const EDGES = ["North", "South", "East", "West", "NorthEast", "NorthWest", "SouthEast", "SouthWest"] as const;

  const appWindow = getCurrentWindow();
  const state = new WindowState();

  onMount(() => state.watch());

  function startResize(event: MouseEvent, edge: (typeof EDGES)[number]) {
    if (event.button !== 0) return;
    event.preventDefault();
    appWindow.startResizeDragging(edge);
  }
</script>

{#if !state.maximized && !state.fullscreen}
  {#each EDGES as edge (edge)}
    <div
      class="resize-handle {edge.toLowerCase()}"
      role="presentation"
      onmousedown={(event) => startResize(event, edge)}
    ></div>
  {/each}
{/if}
