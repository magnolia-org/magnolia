<script lang="ts">
  import { untrack } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { getImageUrl } from "../api/tmdb";
  import { watchProgressStore } from "../stores/watchProgressStore";
  import { hasAired, type ListedEpisode } from "../title/episodes";
  import Button from "../ui/Button.svelte";
  import Select from "../ui/Select.svelte";
  import Skeleton from "../ui/Skeleton.svelte";
  import { episodeKey } from "../utils/episodeKeys";
  import { fadeInImage } from "../utils/fadeInImage";
  import { formatDate, formatMinutes } from "../utils/format";
  import { panelSlide } from "./panelSlide";
  import type { Player } from "./player.svelte";
  import "../../styles/player/episodes-panel.css";

  let { player }: { player: Player } = $props();

  const { guide, request } = $derived(player);

  let season = $state(untrack(() => request.seasonNum ?? 1));

  const episodes = $derived(guide.episodes(season));
  const seasonOptions = $derived(
    guide.seasonNumbers.map((number) => ({ id: number, label: number === 0 ? "Specials" : `Season ${number}` })),
  );

  $effect(() => {
    guide.loadSeason(season);
  });

  function describe({ episode }: ListedEpisode): string {
    if (!hasAired(episode) && episode.air_date) return `Airs ${formatDate(episode.air_date, "short")}`;
    return episode.runtime ? formatMinutes(episode.runtime) : "";
  }

  function scrollIntoView(playing: boolean): Attachment<HTMLElement> {
    return (row) => {
      if (playing) row.scrollIntoView({ block: "center" });
    };
  }
</script>

<aside class="episodes-panel" aria-label="Episodes" transition:panelSlide>
  <header>
    <h3>Episodes</h3>
    <Select label="Season" options={seasonOptions} bind:value={season} />
    <Button kind="bare" icon="ri-close-line" label="Close" onclick={() => (player.panel = null)} />
  </header>
  <div class="episodes-panel-list">
    {#if episodes}
      {#each episodes as listed (listed.number)}
        {const { episode, name, number, numberLabel } = $derived(listed)}
        {const playing = $derived(guide.isPlaying(listed))}
        {const watched = $derived($watchProgressStore[episodeKey(request.mediaId, season, number)]?.watched)}
        <button
          type="button"
          class={{ watched }}
          aria-current={playing}
          disabled={!guide.canPlay(listed)}
          onclick={() => !playing && player.playEpisode(season, number)}
          {@attach scrollIntoView(playing)}
        >
          <span class="episodes-panel-still">
            {#if episode.still_path}
              <img src={getImageUrl(episode.still_path, "w300")} alt="" loading="lazy" {@attach fadeInImage} />
            {:else}
              <i class="ri-film-line" aria-hidden="true"></i>
            {/if}
          </span>
          <span>
            <strong>{numberLabel}. {name}</strong>
            <small>{playing ? "Playing" : describe(listed)}</small>
          </span>
          {#if watched}<i class="ri-checkbox-circle-fill" role="img" aria-label="Watched"></i>{/if}
        </button>
      {/each}
    {:else}
      {#each { length: 6 } as _, i (i)}
        <div class="episodes-panel-skeleton">
          <Skeleton width="124px" height="70px" radius="10px" order={i} />
          <Skeleton width="70%" height="14px" order={i} />
        </div>
      {/each}
    {/if}
  </div>
</aside>
