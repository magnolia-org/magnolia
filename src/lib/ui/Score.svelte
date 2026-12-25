<script lang="ts">
  import { getRatingColor } from "../utils/colorUtils";
  import "../../styles/ui/score.css";

  let { value }: { value: number | undefined } = $props();
</script>

{#if value}
  <span class="ui-score" style:--score-color={getRatingColor(value)}>
    <i class="ri-star-fill" aria-hidden="true"></i>{value.toFixed(1)}
  </span>
{/if}
