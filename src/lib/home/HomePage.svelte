<script lang="ts">
  import { HOME_ROWS } from "../api/browseLists";
  import { emitAppEvent } from "../app/events";
  import { connection } from "../offline/connection.svelte";
  import { myListStore } from "../stores/listStore";
  import { watchHistoryStore } from "../stores/watchHistoryStore";
  import Button from "../ui/Button.svelte";
  import ConfirmDialog from "../ui/ConfirmDialog.svelte";
  import WideTile from "../ui/WideTile.svelte";
  import { titleKey } from "../utils/episodeKeys";
  import { mediaTypeOf } from "../utils/media";
  import BrowseRow from "./BrowseRow.svelte";
    import HomeHeroSkeleton from "./HomeHeroSkeleton.svelte";
  import MediaRow from "./MediaRow.svelte";
  import RecommendedHero from "./RecommendedHero.svelte";
  import { recommendationDeck } from "./recommendationDeck.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/home/home-page.css";

  interface Props {
    hideRecommendations: boolean;
    /** whether artwork reaches, or is about to reach, the top of the page */
    hasArt?: boolean;
  }

  let { hideRecommendations, hasArt = $bindable(false) }: Props = $props();

  let confirmingClear = $state(false);

  const shown = $derived(hideRecommendations ? null : recommendationDeck.shown);
  const heroLoading = $derived(!hideRecommendations && recommendationDeck.loading);

  $effect(() => {
    hasArt = shown !== null || heroLoading;
  });

  $effect(() => {
    if (!hideRecommendations && !connection.offline) recommendationDeck.update($myListStore, $watchHistoryStore);
  });

  function clearHistory() {
    confirmingClear = false;
    watchHistoryStore.clear();
  }
</script>

<div class={["home-page app-surface", { "no-hero": !shown && !heroLoading }]}>
  {#if shown}
    <RecommendedHero {shown} />
  {:else if heroLoading}
    <HomeHeroSkeleton />
  {/if}

  <div class="home-rows">
    {#if $watchHistoryStore.length > 0}
      <MediaRow title="Recently watched">
        {#snippet action()}
          <Button size="small" icon="ri-delete-bin-line" onclick={() => (confirmingClear = true)}>Clear</Button>
        {/snippet}
        {#each $watchHistoryStore as item (titleKey(item.id, mediaTypeOf(item)))}
          <WideTile
            {item}
            history={item}
            onremove={() => watchHistoryStore.removeItem(item.id, mediaTypeOf(item))}
          />
        {/each}
      </MediaRow>
    {/if}

    {#if $myListStore.length > 0}
      <MediaRow title="My List" onviewall={() => emitAppEvent("viewAll", { title: "My List", customItems: $myListStore })}>
        {#each $myListStore as item (titleKey(item.id, mediaTypeOf(item)))}<WideTile {item} />{/each}
      </MediaRow>
    {/if}

    {#each HOME_ROWS as row (row.category)}<BrowseRow {...row} />{/each}
  </div>
</div>

{#if confirmingClear}
  <ConfirmDialog
    title="Clear Recently watched?"
    message="Every title will be removed from Recently watched. Your progress is kept, so opening a title again still resumes where you left off."
    confirmLabel="Clear"
    oncancel={() => (confirmingClear = false)}
    onconfirm={clearHistory}
  />
{/if}
