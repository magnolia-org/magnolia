<script lang="ts">
  import "../../styles/ui/countdown.css";

  /** a ring that runs out along with the time left */
  let { duration }: { duration: number } = $props();
</script>

<svg class="ui-countdown" style:--duration="{duration}ms" viewBox="0 0 20 20" aria-hidden="true">
  <circle cx="10" cy="10" r="8" />
  <circle cx="10" cy="10" r="8" pathLength="100" />
</svg>
