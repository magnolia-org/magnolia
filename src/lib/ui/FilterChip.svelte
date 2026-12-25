<script lang="ts">
  import "../../styles/ui/filter-chip.css";

  interface Props {
    label: string;
    icon: string;
    count?: number;
    active: boolean;
  }

  let { label, icon, count, active = $bindable() }: Props = $props();
</script>

<button type="button" class={["filter-chip", { active }]} aria-pressed={active} onclick={() => (active = !active)}>
  <i class={icon} aria-hidden="true"></i>{label}{#if count !== undefined}<small>{count}</small>{/if}
</button>
