<script lang="ts">
  import type { Snippet } from "svelte";
  import "../../styles/ui/switch.css";

  interface Props {
    icon: string;
    label: string;
    /** makes the whole row a switch */
    checked?: boolean;
    onclick?: () => void;
    /** what the row shows or offers at its end */
    children?: Snippet;
  }

  let { icon, label, checked, onclick, children }: Props = $props();
</script>

{#snippet content()}
  <i class={icon} aria-hidden="true"></i>
  <span>{label}</span>
  {#if checked !== undefined}<span class="ui-switch"></span>{/if}
  {@render children?.()}
{/snippet}

{#if onclick}
  <button
    type="button"
    class="setting-row"
    role={checked === undefined ? undefined : "switch"}
    aria-checked={checked}
    {onclick}
  >
    {@render content()}
  </button>
{:else}
  <div class="setting-row">{@render content()}</div>
{/if}
