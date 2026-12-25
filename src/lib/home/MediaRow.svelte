<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "../ui/Button.svelte";
  import Scroller from "../ui/Scroller.svelte";
  import "../../styles/home/media-row.css";

  interface Props {
    title: string;
    /** shows a button that opens the whole list */
    onviewall?: () => void;
    /** another button for the heading */
    action?: Snippet;
    children: Snippet;
  }

  let { title, onviewall, action, children }: Props = $props();
</script>

<section class="media-row">
  <div class="media-row-heading">
    <h2>{title}</h2>
    {@render action?.()}
    {#if onviewall}
      <Button size="small" onclick={onviewall}>View all<i class="ri-arrow-right-s-line" aria-hidden="true"></i></Button>
    {/if}
  </div>
  <Scroller>{@render children()}</Scroller>
</section>
