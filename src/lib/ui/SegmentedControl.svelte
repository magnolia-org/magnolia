<script lang="ts" module>
  export interface Segment<Id> {
    id: Id;
    label: string;
    /** shown in place of the label */
    icon?: string;
    count?: number;
  }
</script>

<script lang="ts" generics="Id extends string | number">
  import "../../styles/ui/segmented-control.css";

  let { options, value = $bindable(), label }: { options: Segment<Id>[]; value: Id; label?: string } = $props();
</script>

<div class="segmented-control" role="group" aria-label={label}>
  {#each options as { id, label, icon, count } (id)}
    <button
      type="button"
      class={{ active: id === value, "icon-only": icon }}
      aria-label={icon && label}
      aria-pressed={id === value}
      title={icon && label}
      onclick={() => (value = id)}
    >
      {#if icon}<i class={icon} aria-hidden="true"></i>{:else}{label}{/if}
      {#if count !== undefined}<small>{count}</small>{/if}
    </button>
  {/each}
</div>
