<script lang="ts">
  import { untrack } from "svelte";
  import { downloads } from "../downloads/downloadStore.svelte";
  import HomeHero from "../home/HomeHero.svelte";
  import { openModal } from "../stores/modalStore";
  import { playFace } from "../title/playTarget";
  import type { MediaType } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import Notice from "../ui/Notice.svelte";
  import SegmentedControl from "../ui/SegmentedControl.svelte";
  import { episodeCode } from "../utils/media";
  import { connection } from "./connection.svelte";
  import { downloadDeck } from "./downloadDeck.svelte";
  import DownloadedTile from "./DownloadedTile.svelte";
  import { library } from "./library.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/home/home-page.css";
  import "../../styles/offline/offline-home.css";

  interface Props {
    hideHero: boolean;
    /** whether artwork reaches the top of the page */
    hasArt?: boolean;
  }

  let { hideHero, hasArt = $bindable(false) }: Props = $props();

  let kind = $state<"all" | MediaType>("all");

  const titles = $derived(kind === "all" ? library.titles : library.titles.filter(({ mediaType }) => mediaType === kind));
  const shown = $derived(hideHero ? null : downloadDeck.shown);
  const shownTitle = $derived(shown && library.find(shown.item));

  $effect(() => {
    hasArt = shownTitle != null;
  });

  $effect(() => {
    void downloads.finished.length;
    untrack(() => library.loadDetails());
  });

  $effect(() => {
    const { titles, detailsLoaded } = library;
    if (detailsLoaded) untrack(() => downloadDeck.update(titles));
  });
</script>

<div class={["home-page offline-home app-surface", { "no-hero": !shownTitle }]}>
  {#if library.titles.length === 0}
    <Notice icon="ri-wifi-off-line" title="You're offline" text="Your downloads will show up here.">
      {#if !connection.chosen}
        <Button icon="ri-refresh-line" disabled={connection.checking} onclick={() => connection.check()}>Try again</Button>
      {/if}
    </Notice>
  {:else}
    {#if shown && shownTitle}
      {const { next, mediaType, progress } = $derived(shownTitle)}
      <HomeHero
        deck={downloadDeck}
        {shown}
        label="Downloaded titles"
        icon="ri-folder-check-line"
        face={playFace(progress, mediaType === "movie" ? "" : episodeCode(next.season, next.episode))}
      />
    {/if}
    <section class="offline-titles">
      <div class="offline-titles-heading">
        <h2>Downloaded</h2>
        <SegmentedControl
          label="Show"
          options={[
            { id: "all", label: "All" },
            { id: "tv", label: "Shows" },
            { id: "movie", label: "Movies" },
          ]}
          bind:value={kind}
        />
        <Button size="small" onclick={() => openModal("downloads")}>
          Manage<i class="ri-arrow-right-s-line" aria-hidden="true"></i>
        </Button>
      </div>
      <div class="offline-titles-grid">
        {#each titles as title (title.key)}<DownloadedTile {title} />{/each}
      </div>
    </section>
  {/if}
</div>
