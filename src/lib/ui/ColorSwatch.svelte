<script lang="ts">
  import "../../styles/ui/color-swatch.css";

  let { label, value, onchange }: { label: string; value: string; onchange: (color: string) => void } = $props();
</script>

<input
  type="color"
  class="color-swatch"
  aria-label={label}
  title={label}
  {value}
  oninput={({ currentTarget }) => onchange(currentTarget.value)}
/>
