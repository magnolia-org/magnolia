<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import type { TorrentResult } from "../types/search";
  import { formatBytes } from "../utils/format";
  import { confirmFace } from "./confirmFace";
  import QualityPlate from "./QualityPlate.svelte";
  import Seeders from "./Seeders.svelte";
  import { isPack } from "./sourceList";
  import { sourceMarks, sourceOrigin, sourceSpecs, type SourceHeading } from "./sourceLabels";
  import "../../styles/sources/source-row.css";

  interface Props {
    result: TorrentResult;
    heading: SourceHeading;
    isMovie: boolean;
    /** shown large with artwork behind it */
    best?: boolean;
    lastUsed: boolean;
    downloading: boolean;
    /** bytes for each episode of a pack, shown in place of its whole size */
    episodeSize: number | null;
    /** the backdrop for the best match, episode pictures for a pack */
    art: string[];
    onselect: () => void;
  }

  let { result, heading, isMovie, best = false, lastUsed, downloading, episodeSize, art, onselect }: Props = $props();

  const compact = $derived(!best && !isMovie && !isPack(result));
  const plateSize = $derived(best ? "large" : compact ? "small" : "medium");
  const marks = $derived([...sourceMarks(result), ...(lastUsed ? ["Last used"] : [])]);
  const face = $derived(confirmFace(downloading));
  const [amount, unit] = $derived((episodeSize ? formatBytes(episodeSize) : result.size).split(" "));
</script>

<button
  type="button"
  class={["source-row", { best, compact, "with-pictures": !best && art.length > 0 }]}
  title={sourceOrigin(result)}
  onclick={onselect}
>
  {#if best && art[0]}<img class="source-backdrop" src={getImageUrl(art[0], "w1280")} alt="" />{/if}
  <QualityPlate resolution={result.resolution} hdr={result.hdr} size={plateSize} />
  {#if !best && art.length > 0}
    <span class="source-pictures">
      {#each art as path (path)}<img src={getImageUrl(path, "w300")} alt="" loading="lazy" />{/each}
    </span>
  {/if}
  <span class="source-info">
    {#if best}<span class="source-mark main">Best match</span>{/if}
    <span class="source-heading">
      <strong>{heading.name}</strong>
      {#if heading.detail}<span>{heading.detail}</span>{/if}
      {#each marks as mark (mark)}<span class="source-mark">{mark}</span>{/each}
    </span>
    <span class="source-specs">
      {#each sourceSpecs(result, isMovie) as { icon, text, title } (icon)}
        <span {title}><i class={icon} aria-hidden="true"></i>{text}</span>
      {/each}
    </span>
    {#if !compact}<span class="source-name">{result.title}</span>{/if}
  </span>
  <span class="source-size">
    <span><strong>{amount}</strong> {unit}</span>
    {#if episodeSize}<small>an episode</small>{/if}
  </span>
  <Seeders seeds={result.seeds} />
  {#if best}
    <!-- looks like a button, but the whole row is one -->
    <span class="ui-button main"><i class={face.icon} aria-hidden="true"></i>{face.label}</span>
  {/if}
</button>
