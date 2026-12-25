<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import DownloadButton from "../downloads/DownloadButton.svelte";
  import type { Download } from "../types/downloads";
  import type { WatchProgressEntry } from "../types/backend";
  import Score from "../ui/Score.svelte";
  import { formatDate } from "../utils/format";
  import { fadeInImage } from "../utils/fadeInImage";
  import { hasAired, watchedFraction, type ListedEpisode } from "./episodes";

  interface Props {
    listed: ListedEpisode;
    progress: WatchProgressEntry | undefined;
    /** the episode that plays next */
    current: boolean;
    download: Download | undefined;
    onclick: () => void;
    ondownload: () => void;
  }

  let { listed, progress, current, download, onclick, ondownload }: Props = $props();

  const { episode, name, numberLabel } = $derived(listed);
  const watched = $derived(Boolean(progress?.watched));
  const fraction = $derived(watched ? 0 : watchedFraction(progress));
  const aired = $derived(hasAired(episode));
</script>

<div class="episode-item">
  <button type="button" class={["episode-row", { watched, current }]} {onclick}>
    <span class="episode-still">
      {#if episode.still_path}
        <img src={getImageUrl(episode.still_path, "w300")} alt="" loading="lazy" decoding="async" {@attach fadeInImage} />
      {:else}
        <i class="ri-film-line" aria-hidden="true"></i>
      {/if}
      {#if watched}
        <i class="episode-watched ri-checkbox-circle-fill" role="img" aria-label="Watched"></i>
      {:else if fraction > 0}
        <span class="episode-progress"><b style:width="{fraction * 100}%"></b></span>
      {/if}
    </span>
    <span>
      <strong class="episode-name"><span class="episode-number">{numberLabel}</span>{name}</strong>
      {#if episode.overview}<span class="episode-overview">{episode.overview}</span>{/if}
    </span>
    <span class={["episode-date", { aired }]}>
      {#if episode.air_date}{aired ? "" : "Airs "}{formatDate(episode.air_date, "short")}{/if}
    </span>
    <span class="episode-date">{episode.runtime ? `${episode.runtime}m` : ""}</span>
    <Score value={episode.vote_average} />
  </button>
  {#if aired}
    <div class="episode-download">
      <DownloadButton items={[download]} noun="episode {numberLabel}" onstart={ondownload} />
    </div>
  {/if}
</div>
