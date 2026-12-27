<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import AboutDialog from "./lib/about/AboutDialog.svelte";
  import { onAppEvent } from "./lib/app/events";
  import { navigation } from "./lib/app/navigation.svelte";
  import { handleKeydown, handleMouseup } from "./lib/app/shortcuts";
  import BrowsePage from "./lib/browse/BrowsePage.svelte";
  import DownloadsDialog from "./lib/downloads/DownloadsDialog.svelte";
  import WatchedToast from "./lib/downloads/WatchedToast.svelte";
  import ExtensionsDialog from "./lib/extensions/ExtensionsDialog.svelte";
  import HomePage from "./lib/home/HomePage.svelte";
  import BackOnlineToast from "./lib/offline/BackOnlineToast.svelte";
  import { connection } from "./lib/offline/connection.svelte";
  import OfflineHome from "./lib/offline/OfflineHome.svelte";
  import LoadingScreen from "./lib/player/LoadingScreen.svelte";
  import { playback } from "./lib/player/playbackSession.svelte";
  import VideoPlayer from "./lib/player/VideoPlayer.svelte";
  import { activeModal, closeModal } from "./lib/stores/modalStore";
  import { settings } from "./lib/stores/settingsStore.svelte";
  import TitlePage from "./lib/title/TitlePage.svelte";
  import TitleBar from "./lib/titlebar/TitleBar.svelte";
  import WindowResizeHandles from "./lib/titlebar/WindowResizeHandles.svelte";
  import Scrollbar from "./lib/ui/Scrollbar.svelte";
  import Tooltip from "./lib/ui/Tooltip.svelte";
  import UpdateToast from "./lib/updates/UpdateToast.svelte";
  import { titleKey } from "./lib/utils/episodeKeys";
  import { isLinux, isMacOS } from "./lib/utils/platform";
  import { scrollHoverGuard } from "./lib/utils/scrollHoverGuard";
  import "./styles/app.css";

  let searchOpen = $state(false);
  let titleScrolled = $state(false);
  let homeHasArt = $state(false);
  let offlineHasArt = $state(false);
  let contentScrolled = $state(false);

  const title = $derived(navigation.title);
  const watching = $derived(playback.isWatching);
  const onHome = $derived(!title && navigation.browsePages.length === 0);
  const overArt = $derived.by(() => {
    if (searchOpen) return false;
    if (playback.loading) return true;
    if (title) return !titleScrolled;
    return onHome && (connection.offline ? offlineHasArt : homeHasArt) && !contentScrolled;
  });
  // they come back when loading fails, along with the other ways out
  const toolsHidden = $derived(playback.loading !== null && playback.loading.stage !== "error");
  const titleIsLoading = $derived(title !== null && playback.concerns(title.media.id, title.media.media_type));

  $effect(() => {
    document.body.classList.toggle("video-active", watching);
  });

  $effect(() => {
    if (isMacOS) invoke("set_traffic_lights_visible", { visible: !playback.hidesWindowFrame }).catch(() => {});
  });

  onMount(() => {
    const unlisten = [
      onAppEvent("openMediaDetail", (media) => navigation.openFromEvent(media)),
      onAppEvent("viewAll", (page) => navigation.openBrowsePage(page)),
      onAppEvent("openVideoPlayer", (request) => playback.open(request)),
    ];
    return () => unlisten.forEach((stop) => stop());
  });
</script>

<svelte:window onkeydown={handleKeydown} onmouseup={handleMouseup} />

<main class={["app", { "video-active": watching }]}>
  {#if $activeModal === "downloads"}
    <DownloadsDialog onclose={closeModal} />
  {:else if $activeModal === "extensions"}
    <ExtensionsDialog onclose={closeModal} />
  {:else if $activeModal === "about"}
    <AboutDialog onclose={closeModal} />
  {/if}

  <div class={["titlebar-wrapper", { hidden: playback.hidesWindowFrame }]}>
    <TitleBar bind:searchOpen immersive={watching} {overArt} {toolsHidden} />
  </div>

  {#if playback.player}
    {#key playback.player}
      <VideoPlayer request={playback.player} />
    {/key}
  {/if}

  <!-- pages are hidden rather than unmounted under another one, so their lists stay loaded -->
  <div
    class={["content-scroll", { covered: title || watching }]}
    id="main-content"
    bind:this={navigation.scroller}
    onscroll={({ currentTarget }) => (contentScrolled = currentTarget.scrollTop > 0)}
    {@attach scrollHoverGuard}
  >
    <div>
      <div hidden={navigation.browsePages.length > 0 || connection.offline}>
        <HomePage hideRecommendations={settings.values.hide_recommendations} bind:hasArt={homeHasArt} />
      </div>
      {#if connection.offline}
        <div hidden={navigation.browsePages.length > 0}>
          <OfflineHome hideHero={settings.values.hide_recommendations} bind:hasArt={offlineHasArt} />
        </div>
      {/if}
      {#each navigation.browsePages as page (page)}
        <div hidden={page !== navigation.browsePages.at(-1)}><BrowsePage {page} /></div>
      {/each}
    </div>
  </div>
  {#if !title && !watching}<Scrollbar scroller={navigation.scroller ?? undefined} />{/if}

  {#if title}
    {#key titleKey(title.media.id, title.media.media_type)}
      <TitlePage media={title.media} view={title.view} intent={title.intent} bind:scrolled={titleScrolled} />
    {/key}
  {/if}

  {#if playback.loading && !titleIsLoading}
    <LoadingScreen loading={playback.loading} />
  {/if}

  <div class="toasts">
    <BackOnlineToast />
    <WatchedToast />
    <UpdateToast />
  </div>
  <Tooltip />

  {#if isLinux}
    <WindowResizeHandles />
  {/if}
</main>
