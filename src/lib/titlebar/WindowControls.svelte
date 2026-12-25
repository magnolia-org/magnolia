<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { onMount } from "svelte";
  import { playback } from "../player/playbackSession.svelte";
  import { isLinux, isWindows } from "../utils/platform";
  import { NativeMaximizeButton } from "./nativeMaximizeButton.svelte";
  import { WindowState } from "./windowState.svelte";
  import "../../styles/window-controls.css";

  const appWindow = getCurrentWindow();
  const state = new WindowState();
  const nativeButton = new NativeMaximizeButton(toggleMaximize);

  onMount(() => state.watch());

  function toggleMaximize() {
    appWindow.toggleMaximize();
  }
</script>

<!-- most linux desktops draw round buttons -->
<div class={["window-controls", { round: isLinux, unfocused: !state.focused }]}>
  <button type="button" aria-label="Minimize" onclick={() => appWindow.minimize()}>
    <svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2.5 7h9" /></svg>
  </button>
  <button
    type="button"
    class={{ hovered: nativeButton.hovered, pressed: nativeButton.pressed }}
    aria-label={state.maximized ? "Restore" : "Maximize"}
    onclick={toggleMaximize}
    {@attach isWindows && !playback.hidesWindowFrame && nativeButton.cover}
  >
    <svg viewBox="0 0 14 14" aria-hidden="true">
      {#if state.maximized}
        <rect x="2" y="4.5" width="7.5" height="7.5" rx="2" />
        <path d="M5 2.4h4.6a2.4 2.4 0 0 1 2.4 2.4V9" />
      {:else}
        <rect x="2.5" y="2.5" width="9" height="9" rx="2.2" />
      {/if}
    </svg>
  </button>
  <button type="button" class="close" aria-label="Close" onclick={() => appWindow.close()}>
    <svg viewBox="0 0 14 14" aria-hidden="true"><path d="M3 3l8 8M11 3l-8 8" /></svg>
  </button>
</div>
