<script lang="ts">
  import "../../styles/ui/progress-ring.css";

  /** `value` goes from 0 to 1. no label where something else already says it */
  let { value, label }: { value: number; label?: string } = $props();
</script>

<span class="progress-ring" role={label ? "img" : undefined} aria-label={label} aria-hidden={!label} style:--ring-progress="{value * 100}%"></span>
