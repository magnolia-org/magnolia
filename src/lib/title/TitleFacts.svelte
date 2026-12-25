<script lang="ts">
  import { emitAppEvent } from "../app/events";
  import type { MediaDetails, Tag } from "../types/tmdb";
  import TagList from "../ui/TagList.svelte";
  import { formatMoney } from "../utils/format";
  import "../../styles/title/facts.css";

  let { details }: { details: MediaDetails } = $props();

  const names = (items: { name: string }[] = []) => items.map((item) => item.name).join(", ");

  const facts = $derived(
    [
      { label: "Status", value: details.status },
      { label: "Language", value: details.original_language?.toUpperCase() },
      { label: "Votes", value: details.vote_count?.toLocaleString("en-US") },
      { label: "Budget", value: details.budget ? formatMoney(details.budget) : "" },
      { label: "Revenue", value: details.revenue ? formatMoney(details.revenue) : "" },
      { label: "Production", value: names(details.production_companies) },
      { label: "Network", value: names(details.networks) },
      { label: "Created by", value: names(details.created_by) },
    ].filter((fact) => fact.value),
  );
  const keywords = $derived(details.keywords?.keywords ?? details.keywords?.results ?? []);

  function openTag(tag: Tag, category: "discover_by_genre" | "discover_by_keyword") {
    emitAppEvent("viewAll", { title: tag.name, type: "all", category, filterId: tag.id });
  }
</script>

<dl class="title-facts">
  {#each facts as { label, value } (label)}
    <dt>{label}</dt>
    <dd>{value}</dd>
  {/each}
  {#if details.genres?.length}
    <dt>Genres</dt>
    <dd><TagList tags={details.genres} onselect={(tag) => openTag(tag, "discover_by_genre")} /></dd>
  {/if}
  {#if keywords.length > 0}
    <dt>Keywords</dt>
    <dd><TagList tags={keywords} onselect={(tag) => openTag(tag, "discover_by_keyword")} /></dd>
  {/if}
</dl>
