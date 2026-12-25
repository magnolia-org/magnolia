<script lang="ts">
  import { fade } from "svelte/transition";
  import { formatBytes } from "../utils/format";
  import { mediaTitle } from "../utils/media";
  import type { DownloadGroup } from "./downloadGroups";
  import "../../styles/downloads/storage-bar.css";

  interface Props {
    /** titles that take up space, in the order of their parts */
    groups: DownloadGroup[];
    /** by group key */
    colors: Map<string, string>;
  }

  let { groups, colors }: Props = $props();

  const FADE_MS = 100;

  let hoveredKey = $state<string | null>(null);

  const total = $derived(groups.reduce((sum, { size }) => sum + size, 0));
  const hovered = $derived.by(() => {
    const index = groups.findIndex(({ key }) => key === hoveredKey);
    const group = groups[index];
    if (!group) return null;
    const before = groups.slice(0, index).reduce((sum, { size }) => sum + size, 0);
    return { group, middle: (before + group.size / 2) / total };
  });
</script>

<!-- the cards below say the same -->
<div class="storage-bar" aria-hidden="true" onpointerleave={() => (hoveredKey = null)}>
  {#each groups as { key, size } (key)}
    <i
      role="presentation"
      class={{ dimmed: hovered && key !== hoveredKey }}
      style:--share={size}
      style:--color={colors.get(key)}
      onpointerenter={() => (hoveredKey = key)}
    ></i>
  {/each}
  {#if hovered}
    <div class="storage-tooltip" style:--at="{hovered.middle * 100}%" transition:fade={{ duration: FADE_MS }}>
      <strong>{mediaTitle(hovered.group.media)}</strong>
      <span>{formatBytes(hovered.group.size)}</span>
    </div>
  {/if}
</div>
