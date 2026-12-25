<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import ProgressRing from "./ProgressRing.svelte";
  import "../../styles/ui/button.css";

  interface Props extends HTMLButtonAttributes {
    /** an icon class, or a snippet that draws one */
    icon?: string | Snippet;
    /** shows a ring in place of the icon, filled from 0 to 1 */
    progress?: number;
    kind?: "plain" | "main" | "danger" | "bare" | "solid";
    size?: "small" | "medium" | "large";
    /** names a button that only shows its icon */
    label?: string;
    children?: Snippet;
  }

  let { icon, progress, kind = "plain", size = "medium", label, children, ...rest }: Props = $props();
</script>

<button
  type="button"
  {...rest}
  class={["ui-button", kind, size, { "icon-only": !children }]}
  aria-label={label}
  title={label}
>
  {#if progress !== undefined}
    <ProgressRing value={progress} />
  {:else if typeof icon === "string"}
    <i class={icon} aria-hidden="true"></i>
  {:else}
    {@render icon?.()}
  {/if}
  {@render children?.()}
</button>
