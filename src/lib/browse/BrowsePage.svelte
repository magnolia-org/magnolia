<script lang="ts">
  import { untrack } from "svelte";
  import { navigation } from "../app/navigation.svelte";
  import type { BrowsePage } from "../types/navigation";
  import Button from "../ui/Button.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import MediaTile from "../ui/MediaTile.svelte";
  import Notice from "../ui/Notice.svelte";
  import Skeleton from "../ui/Skeleton.svelte";
  import { titleKey } from "../utils/episodeKeys";
  import { mediaTypeOf } from "../utils/media";
  import { BrowseList } from "./browseList.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/browse/browse-page.css";

  /** a new list mounts a new page, so `page` never changes */
  let { page }: { page: BrowsePage } = $props();

  const FIRST_LOAD_SKELETONS = 18;
  const MORE_SKELETONS = 6;
  // how far below the window the next page is fetched
  const LOAD_AHEAD = "600px";

  const list = untrack(() => new BrowseList(page));

  let headingHidden = $state(false);

  function trackHeading(heading: HTMLElement) {
    const observer = new IntersectionObserver(([entry]) => (headingHidden = !entry!.isIntersecting), {
      root: navigation.scroller,
      rootMargin: "-50px 0px 0px",
    });
    observer.observe(heading);
    return () => observer.disconnect();
  }

  function loadWhenNear(end: HTMLElement) {
    const observer = new IntersectionObserver(([entry]) => entry!.isIntersecting && list.loadMore(), {
      root: navigation.scroller,
      rootMargin: `0px 0px ${LOAD_AHEAD}`,
    });
    observer.observe(end);
    return () => observer.disconnect();
  }
</script>

{#snippet back()}
  <Button kind="bare" icon="ri-arrow-left-line" onclick={() => navigation.back()}>Back <KeyHint key="Esc" /></Button>
{/snippet}

<div class="browse-page app-surface">
  <div class={["browse-bar", { shown: headingHidden }]} inert={!headingHidden}>
    {@render back()}
    <span>{page.title}</span>
  </div>

  <div class="browse-back">{@render back()}</div>
  <h1 {@attach trackHeading}>{page.title}</h1>

  <div class="browse-grid">
    {#each list.items as item (titleKey(item.id, mediaTypeOf(item)))}<MediaTile {item} fluid />{/each}
    {#if list.hasMore && !list.failed}
      {#each { length: list.items.length > 0 ? MORE_SKELETONS : FIRST_LOAD_SKELETONS }, order}
        <div class="browse-skeleton"><Skeleton height="100%" radius="14px" {order} /></div>
      {/each}
    {/if}
  </div>

  {#if list.failed}
    <Notice icon="ri-wifi-off-line" title="Couldn't load this list" text="Check your connection, then try again.">
      <Button icon="ri-refresh-line" onclick={() => list.loadMore()}>Try again</Button>
    </Notice>
  {:else if list.hasMore}
    <!-- a new one after every page, as a short page can leave it in view without another event -->
    {#key list.items}<div class="browse-end" {@attach loadWhenNear}></div>{/key}
  {:else if list.items.length === 0}
    <Notice icon="ri-inbox-line" title="Nothing here right now" />
  {/if}
</div>
