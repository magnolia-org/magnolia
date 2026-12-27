<script lang="ts">
  import type { ComponentProps } from "svelte";
  import { connection } from "../offline/connection.svelte";
  import { openModal } from "../stores/modalStore";
  import type { Download } from "../types/downloads";
  import Button from "../ui/Button.svelte";
  import { downloadedFraction, percent } from "./downloadLabel";
  import { downloads } from "./downloadStore.svelte";

  interface Props {
    /** what the button stands for, undefined where nothing was downloaded yet */
    items: (Download | undefined)[];
    /** names what it downloads, such as "season 2" */
    noun: string;
    size?: ComponentProps<typeof Button>["size"];
    onstart: () => void;
  }

  let { items, noun, size = "small", onstart }: Props = $props();

  const known = $derived(items.filter((item) => item !== undefined));
  const unfinished = $derived(known.filter(({ state }) => state !== "done"));
  const kind = $derived(size === "large" ? "plain" : "bare");

  /** the rest happens in the menu of the title bar */
  function openMenu(event: MouseEvent) {
    // or the menu would close again, since this click is outside of it
    event.stopPropagation();
    downloads.menuOpen = true;
  }
</script>

{#if connection.offline}
  <!-- nothing can be downloaded, and what is shown has been already -->
{:else if unfinished.some(({ state }) => state === "failed")}
  <Button {kind} {size} icon="ri-error-warning-line" label="Downloading {noun} failed" onclick={openMenu} />
{:else if unfinished.some(({ state }) => state === "queued")}
  <Button {kind} {size} progress={downloadedFraction(items)} label="Downloading {noun}, {percent(items)}" onclick={openMenu} />
{:else if unfinished.length > 0}
  <Button {kind} {size} icon="ri-pause-line" label="Download of {noun} is paused" onclick={openMenu} />
{:else if items.length > 0 && known.length === items.length}
  <Button {kind} {size} icon="ri-folder-check-line" label="Downloaded {noun}" onclick={() => openModal("downloads")} />
{:else}
  <Button
    {kind}
    {size}
    icon="ri-download-2-line"
    label={known.length > 0 ? `Download the rest of ${noun}` : `Download ${noun}`}
    onclick={onstart}
  />
{/if}
