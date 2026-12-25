<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { pushEscapeHandler } from "../utils/escapeStack";
  import { modalBackdrop, modalPanel } from "../utils/modalTransition";
  import "../../styles/ui/base.css";
  import "../../styles/ui/dialog.css";

  interface Props {
    label: string;
    width?: string;
    onclose: () => void;
    children: Snippet;
  }

  let { label, width = "860px", onclose, children }: Props = $props();

  let dialog: HTMLDialogElement;

  onMount(() => {
    dialog.showModal();
    // otherwise the first button takes the focus, and shows its outline on any key press
    dialog.focus();
    return pushEscapeHandler(() => onclose());
  });

  function closeFromBackdrop(event: MouseEvent) {
    if (event.target === dialog) onclose();
  }
</script>

<!-- escape goes through the escape stack, so the browser must not close the dialog on its own -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  class="ui-dialog app-surface"
  tabindex="-1"
  aria-label={label}
  style:--dialog-width={width}
  bind:this={dialog}
  oncancel={(event) => event.preventDefault()}
  onclick={closeFromBackdrop}
  transition:modalBackdrop
>
  <div class="ui-dialog-panel" transition:modalPanel>{@render children()}</div>
</dialog>
