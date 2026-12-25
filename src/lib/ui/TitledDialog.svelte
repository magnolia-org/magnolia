<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "./Button.svelte";
  import Dialog from "./Dialog.svelte";
  import Scrollbar from "./Scrollbar.svelte";
  import "../../styles/ui/titled-dialog.css";

  interface Props {
    title: string;
    subtitle?: string;
    width?: string;
    /** as tall as the window allows, so the dialog doesn't jump while its content loads or gets filtered */
    tall?: boolean;
    onclose: () => void;
    /** buttons next to the close button */
    actions?: Snippet;
    /** rows above the content that don't scroll with it */
    tools?: Snippet;
    footer?: Snippet;
    children: Snippet;
  }

  let { title, subtitle, width = "860px", tall = false, onclose, actions, tools, footer, children }: Props = $props();

  let body = $state<HTMLElement>();
</script>

<Dialog label={title} {width} {onclose}>
  <div class={["titled-dialog", { tall }]}>
    <header class="titled-dialog-header">
      <div>
        <h2>{title}</h2>
        {#if subtitle}<p>{subtitle}</p>{/if}
      </div>
      {@render actions?.()}
      <Button kind="bare" icon="ri-close-line" label="Close" onclick={onclose} />
    </header>
    {@render tools?.()}
    <div class="titled-dialog-content">
      <div class="titled-dialog-body" bind:this={body}>{@render children()}</div>
      <Scrollbar scroller={body} />
    </div>
    {#if footer}<footer class="titled-dialog-footer">{@render footer()}</footer>{/if}
  </div>
</Dialog>
