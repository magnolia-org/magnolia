<script lang="ts" module>
  export interface SelectOption<Id> {
    id: Id;
    label: string;
    icon?: string;
    /** a small picture, such as a flag */
    image?: string;
    /** a few words that explain it */
    hint?: string;
  }
</script>

<script lang="ts" generics="Id extends string | number">
  import Popover from "./Popover.svelte";
  import "../../styles/ui/menu.css";
  import "../../styles/ui/select.css";

  interface Props {
    options: SelectOption<Id>[];
    value: Id;
    label: string;
    /** shows the label inside the button too */
    showLabel?: boolean;
    size?: "small" | "medium";
    menuWidth?: string;
    onchange?: (value: Id) => void;
  }

  let { options, value = $bindable(), label, showLabel = false, size = "medium", menuWidth, onchange }: Props = $props();

  const selected = $derived(options.find(({ id }) => id === value));

  function choose(id: Id) {
    value = id;
    onchange?.(id);
  }
</script>

<Popover align="end" role="listbox" width={menuWidth}>
  {#snippet trigger({ open, toggle })}
    <button
      type="button"
      class={["select-trigger", size]}
      aria-label="{label}: {selected?.label ?? ''}"
      aria-haspopup="listbox"
      aria-expanded={open}
      onclick={toggle}
    >
      {#if showLabel}<small>{label}</small>{/if}
      {#if selected?.image}<img src={selected.image} alt="" />{/if}
      <span>{selected?.label ?? ""}</span>
      <i class="ri-arrow-down-s-line" aria-hidden="true"></i>
    </button>
  {/snippet}
  {#snippet children({ close })}
    {#each options as { id, label, icon, image, hint } (id)}
      <button
        type="button"
        class="menu-row"
        role="option"
        aria-selected={id === value}
        onclick={() => {
          close();
          choose(id);
        }}
      >
        {#if icon}<i class={icon} aria-hidden="true"></i>{/if}
        {#if image}<img src={image} alt="" />{/if}
        <span>{label}</span>
        {#if hint}<small>{hint}</small>{/if}
        {#if id === value}<i class="ri-check-line" aria-hidden="true"></i>{/if}
      </button>
    {/each}
  {/snippet}
</Popover>
