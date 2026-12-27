<script lang="ts">
  import { connection } from "../offline/connection.svelte";
  import type { MediaItem } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import { titleKey } from "../utils/episodeKeys";
  import { mediaTypeOf } from "../utils/media";
  import SearchRow from "./SearchRow.svelte";
  import SearchRowSkeleton from "./SearchRowSkeleton.svelte";
  import type { TitleSearch } from "./titleSearch.svelte";
  import "../../styles/search/search-panel.css";

  interface Props {
    search: TitleSearch;
    open: boolean;
    listId: string;
    onopentitle: (title: MediaItem) => void;
    onsearch: (query: string) => void;
  }

  let { search, open, listId, onopentitle, onsearch }: Props = $props();

  const SKELETON_ROWS = 7;
  // how close to the end of the list the next page is fetched
  const LOAD_AHEAD = 200;

  let list = $state.raw<HTMLElement>();
  let atEnd = $state(true);

  function checkEnd() {
    if (!list) return;
    const remaining = list.scrollHeight - list.scrollTop - list.clientHeight;
    atEnd = remaining < 1;
    if (open && remaining < LOAD_AHEAD) search.loadMore();
  }

  $effect(() => {
    void search.rows;
    checkEnd();
  });

  $effect(() => {
    void search.searchedQuery;
    list?.scrollTo({ top: 0 });
  });

  $effect(() => {
    list?.children[search.highlighted]?.scrollIntoView({ block: "nearest" });
  });
</script>

<!-- the input keeps the focus, whatever gets clicked in here -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="search-panel" inert={!open} onmousedown={(event) => event.preventDefault()}>
  <div class="search-sheet">
    {#if search.showsRecent}
      <div class="search-heading">
        Recent searches
        <button type="button" onclick={() => search.recent.clear()}>Clear</button>
      </div>
    {/if}

    {#if search.rows.length > 0}
      <div
        class={["search-list", { fades: !atEnd }]}
        id={listId}
        role="listbox"
        aria-label={search.showsRecent ? "Recent searches" : "Results"}
        bind:this={list}
        onscroll={checkEnd}
      >
        {#each search.rows as title, index (titleKey(title.id, mediaTypeOf(title)))}
          <SearchRow
            {title}
            id="{listId}-{index}"
            recent={search.showsRecent}
            highlighted={index === search.highlighted}
            onpoint={() => (search.highlighted = index)}
            onopen={() => onopentitle(title)}
          />
        {/each}
      </div>
    {:else if search.outcome === "nothing"}
      <div class="search-message" role="status">
        <div>
          {#if connection.offline}
            <h3>"{search.searchedQuery}" isn't downloaded</h3>
            <p>Only your downloads can be searched offline.</p>
          {:else}
            <h3>Nothing called "{search.searchedQuery}"</h3>
            <p>Check the spelling, or try less of the title.</p>
          {/if}
        </div>
        {#if search.shorterQuery}
          {const shorter = $derived(search.shorterQuery)}
          <Button icon="ri-search-line" onclick={() => onsearch(shorter)}>
            Search "{shorter}" <KeyHint key="Enter" />
          </Button>
        {/if}
      </div>
    {:else if search.outcome === "failed"}
      <div class="search-message" role="alert">
        <div>
          <h3>The search didn't go through</h3>
          <p>Check your connection, then try again.</p>
        </div>
        <Button icon="ri-refresh-line" onclick={() => search.retry()}>Try again <KeyHint key="Enter" /></Button>
      </div>
    {:else if search.running}
      <div class="search-list fades">
        {#each { length: SKELETON_ROWS }, order}<SearchRowSkeleton {order} />{/each}
      </div>
    {/if}
  </div>
</div>
