<script lang="ts">
  import { plural } from "../utils/format";
  import "../../styles/sources/seeders.css";

  let { seeds }: { seeds: number } = $props();

  // the bars light up at these seeder counts
  const BARS = [1, 5, 25, 100];
  const FEW = 25;
</script>

<div class={["seeders", { few: seeds < FEW }]} title={plural(seeds, "seeder")}>
  <span class="seeders-bars" aria-hidden="true">
    {#each BARS as minimum (minimum)}<span class={{ lit: seeds >= minimum }}></span>{/each}
  </span>
  <strong>{seeds}</strong>
</div>
