<script lang="ts">
  import type { Snippet } from "svelte";
  import "../../styles/ui/notice.css";

  interface Props {
    icon?: string;
    title: string;
    text?: string;
    /** buttons that help out of the situation */
    children?: Snippet;
  }

  let { icon, title, text, children }: Props = $props();
</script>

<div class="ui-notice" role="status">
  {#if icon}<i class={icon} aria-hidden="true"></i>{/if}
  <strong>{title}</strong>
  {#if text}<p>{text}</p>{/if}
  {#if children}<div class="ui-notice-actions">{@render children()}</div>{/if}
</div>
