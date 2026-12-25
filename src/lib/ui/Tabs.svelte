<script lang="ts" generics="Id extends string">
  import "../../styles/ui/tabs.css";

  interface Props {
    tabs: { id: Id; label: string }[];
    active: Id;
  }

  let { tabs, active = $bindable() }: Props = $props();
</script>

<div class="ui-tabs" role="tablist">
  {#each tabs as { id, label } (id)}
    <button
      type="button"
      role="tab"
      class={["ui-tab", { active: id === active }]}
      aria-selected={id === active}
      data-label={label}
      onclick={() => (active = id)}
    >
      {label}
    </button>
  {/each}
</div>
