<script lang="ts" module>
  export interface MenuItem {
    label: string;
    icon: string;
    run: () => void;
    /** draws a line above this item */
    divided?: boolean;
  }
</script>

<script lang="ts">
  import Button from "./Button.svelte";
  import Popover from "./Popover.svelte";
  import "../../styles/ui/menu.css";

  let { label, items }: { label: string; items: MenuItem[] } = $props();
</script>

<Popover>
  {#snippet trigger({ open, toggle })}
    <Button size="large" icon="ri-more-fill" {label} aria-haspopup="menu" aria-expanded={open} onclick={toggle} />
  {/snippet}
  {#snippet children({ close })}
    {#each items as item (item.label)}
      {#if item.divided}<hr class="menu-divider" />{/if}
      <button
        type="button"
        class="menu-row"
        role="menuitem"
        onclick={() => {
          close();
          item.run();
        }}
      >
        <i class={item.icon} aria-hidden="true"></i><span>{item.label}</span>
      </button>
    {/each}
  {/snippet}
</Popover>
