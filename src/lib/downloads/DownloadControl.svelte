<script lang="ts">
  import type { Download } from "../types/downloads";
  import { downloadedFraction } from "./downloadLabel";
  import { downloads } from "./downloadStore.svelte";
  import "../../styles/downloads/download-control.css";

  interface Props {
    /** ones that aren't done yet */
    items: Download[];
    /** what the ring shows the progress of, when finished ones count too */
    all?: Download[];
    /** what it pauses, for its label */
    name: string;
    small?: boolean;
  }

  let { items, all = items, name, small = false }: Props = $props();

  const running = $derived(items.filter(({ state }) => state === "queued"));
  const face = $derived.by(() => {
    if (running.length > 0) return { icon: "ri-pause-fill", verb: "Pause" };
    if (items.some(({ state }) => state === "failed")) return { icon: "ri-refresh-line", verb: "Retry" };
    return { icon: "ri-play-fill", verb: "Resume" };
  });

  function toggle() {
    if (running.length > 0) downloads.pause(running);
    else downloads.resume(items);
  }
</script>

<button
  type="button"
  class={["download-control", { small, running: running.length > 0 }]}
  style:--downloaded="{downloadedFraction(all) * 100}%"
  title="{face.verb} {name}"
  aria-label="{face.verb} {name}"
  onclick={toggle}
>
  <i class={face.icon} aria-hidden="true"></i>
</button>
