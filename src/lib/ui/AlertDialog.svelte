<script lang="ts">
  import type { Snippet } from "svelte";
  import Dialog from "./Dialog.svelte";
  import "../../styles/ui/alert-dialog.css";

  interface Props {
    title: string;
    message: string;
    onclose: () => void;
    /** the buttons */
    children: Snippet;
    details?: Snippet;
  }

  let { title, message, onclose, children, details }: Props = $props();
</script>

<Dialog label={title} width="440px" {onclose}>
  <div class="alert-dialog">
    <h2>{title}</h2>
    <p>{message}</p>
    {@render details?.()}
    <div class="alert-dialog-actions">{@render children()}</div>
  </div>
</Dialog>
