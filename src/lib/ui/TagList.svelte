<script lang="ts">
  import type { Tag } from "../types/tmdb";
  import "../../styles/ui/tag.css";

  let { tags, onselect }: { tags: Tag[]; onselect: (tag: Tag) => void } = $props();
</script>

<div class="ui-tags">
  {#each tags as tag (tag.id)}
    <button type="button" class="ui-tag" onclick={() => onselect(tag)}>{tag.name}</button>
  {/each}
</div>
