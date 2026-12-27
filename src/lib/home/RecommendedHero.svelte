<script lang="ts">
  import { myListStore } from "../stores/listStore";
  import Button from "../ui/Button.svelte";
  import { mediaTypeOf } from "../utils/media";
  import type { ShownPick } from "./heroDeck.svelte";
  import HomeHero from "./HomeHero.svelte";
  import { recommendationDeck } from "./recommendationDeck.svelte";

  let { shown }: { shown: ShownPick } = $props();

  const item = $derived({ ...shown.item, media_type: mediaTypeOf(shown.item) });
  const inMyList = $derived(
    $myListStore.some(({ id, media_type }) => id === item.id && media_type === item.media_type),
  );
</script>

<HomeHero deck={recommendationDeck} {shown} label="Recommendations" icon="ri-sparkling-2-line">
  <Button size="large" icon={inMyList ? "ri-check-line" : "ri-add-line"} onclick={() => myListStore.toggleItem(item)}>
    {inMyList ? "In My List" : "My List"}
  </Button>
</HomeHero>
