<script lang="ts">
  import { onMount } from "svelte";
  import { getImageUrl } from "../api/tmdb";
  import { collectCovers } from "./covers";
  import "../../styles/about/cover-wall.css";

  const COLUMNS = 4;
  const COVERS_PER_COLUMN = 4;

  let columns = $state.raw<string[][]>([]);

  onMount(async () => {
    const covers = await collectCovers(COLUMNS * COVERS_PER_COLUMN);
    columns = Array.from({ length: COLUMNS }, (_, column) => covers.filter((_, index) => index % COLUMNS === column));
  });
</script>

<!-- every column holds its covers twice, so it can drift by half its height and start over unnoticed -->
<div class="cover-wall" aria-hidden="true">
  {#each columns as covers, column (column)}
    <div>
      {#each [...covers, ...covers] as path, index (index)}<img src={getImageUrl(path, "w185")} alt="" />{/each}
    </div>
  {/each}
</div>
