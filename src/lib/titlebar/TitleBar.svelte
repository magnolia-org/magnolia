<script lang="ts">
  import DownloadsMenu from "../downloads/DownloadsMenu.svelte";
  import OfflineMenu from "../offline/OfflineMenu.svelte";
  import SearchBar from "../search/SearchBar.svelte";
  import SettingsMenu from "../settings/SettingsMenu.svelte";
  import { isMacOS } from "../utils/platform";
  import WindowControls from "./WindowControls.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/titlebar.css";

  interface Props {
    searchOpen?: boolean;
    /** see-through, for pages whose artwork reaches the top of the window */
    overArt?: boolean;
    /** keeps the search and the menus out of the way while a video loads */
    toolsHidden?: boolean;
    /** only the logo and the window controls, for the player */
    immersive?: boolean;
  }

  let {
    searchOpen = $bindable(false),
    overArt = false,
    toolsHidden = false,
    immersive = false,
  }: Props = $props();
</script>

{#snippet logo()}
  <div class="titlebar-logo" data-tauri-drag-region></div>
{/snippet}

<!-- macos draws its own window controls on the left, so the logo goes to the right there -->
<header class={["titlebar app-surface", { "over-art": overArt, "tools-hidden": toolsHidden, immersive }]} data-tauri-drag-region>
  {#if !isMacOS}{@render logo()}{/if}
  {#if !immersive}
    <SearchBar bind:open={searchOpen} />
    <div class="titlebar-space" data-tauri-drag-region></div>
    <OfflineMenu />
    <DownloadsMenu />
    <SettingsMenu />
  {:else}
    <div class="titlebar-space" data-tauri-drag-region></div>
  {/if}
  {#if isMacOS}{@render logo()}{:else}<WindowControls />{/if}
</header>
