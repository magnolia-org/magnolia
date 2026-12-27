<script lang="ts">
  import type { Snippet } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { fly } from "svelte/transition";
  import "../../styles/ui/base.css";
  import "../../styles/ui/toast.css";

  interface Props {
    /** an icon class, or a snippet that draws one */
    icon: string | Snippet;
    title: string;
    text?: string;
    width?: string;
    /** what goes at its end, like buttons */
    children?: Snippet;
  }

  let { icon, title, text, width, children }: Props = $props();
</script>

<div
  class="ui-toast app-surface"
  role="status"
  style:--toast-width={width}
  transition:fly={{ x: prefersReducedMotion.current ? 0 : 40, duration: 260 }}
>
  {#if typeof icon === "string"}<i class={icon} aria-hidden="true"></i>{:else}{@render icon()}{/if}
  <div>
    <strong>{title}</strong>
    {#if text}<p>{text}</p>{/if}
  </div>
  {@render children?.()}
</div>
