<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import DownloadButton from "../downloads/DownloadButton.svelte";
  import { downloads } from "../downloads/downloadStore.svelte";
  import { connection } from "../offline/connection.svelte";
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import PlayButton from "../ui/PlayButton.svelte";
  import Score from "../ui/Score.svelte";
  import { formatDate, formatMinutes } from "../utils/format";
  import { episodeCredits } from "./credits";
  import { hasAired, type ListedEpisode } from "./episodes";
  import { episodeFace } from "./playTarget";
  import type { TitleState } from "./titleState.svelte";
  import "../../styles/title/episode-dialog.css";

  interface Props {
    title: TitleState;
    listed: ListedEpisode;
    onselect: (listed: ListedEpisode) => void;
    onplay: (options: { changeSource: boolean }) => void;
    ondownload: () => void;
    onclose: () => void;
  }

  let { title, listed, onselect, onplay, ondownload, onclose }: Props = $props();

  const episode = $derived(listed.episode);
  const siblings = $derived(title.playableBySeason.get(listed.season) ?? []);
  const lastNumber = $derived(title.episodesBySeason.get(listed.season)?.at(-1)?.numberLabel.split("-").at(-1));
  const playable = $derived(!connection.offline || title.isDownloaded(listed));
  const position = $derived(siblings.findIndex((sibling) => sibling.number === listed.number));
  const previous = $derived(siblings[position - 1]);
  const next = $derived(siblings[position + 1]);
  const watched = $derived(Boolean(title.episodeProgress(listed.season, listed.number)?.watched));
  const credits = $derived(episodeCredits(episode));

  function stepWithArrows(event: KeyboardEvent) {
    if (event.altKey || event.metaKey) return;
    const target = { ArrowLeft: previous, ArrowRight: next }[event.key];
    if (!target) return;
    event.preventDefault();
    onselect(target);
  }
</script>

<svelte:window onkeydown={stepWithArrows} />

{#snippet neighbour(target: ListedEpisode, label: string, side: "previous" | "next")}
  <button type="button" class={["episode-neighbour", side]} onclick={() => onselect(target)}>
    {#if target.episode.still_path}<img src={getImageUrl(target.episode.still_path, "w300")} alt="" />{/if}
    <span><small>{label}, episode {target.numberLabel}</small><strong>{target.name}</strong></span>
  </button>
{/snippet}

<Dialog label={listed.name} {onclose}>
  <div class={["episode-dialog", { "no-art": !episode.still_path }]}>
    <div class="episode-dialog-close">
      <Button kind="solid" icon="ri-close-line" label="Close" onclick={onclose} />
    </div>
    {#if episode.still_path}
      <div class="episode-dialog-art"><img src={getImageUrl(episode.still_path, "w1280")} alt="" /></div>
    {/if}

    <div class="episode-dialog-main">
      <p class="episode-dialog-place">Season {listed.season}, episode {listed.numberLabel} of {lastNumber}</p>
      <h2>{listed.name}</h2>
      <div class="episode-dialog-facts">
        <Score value={episode.vote_average} />
        {#if episode.air_date}<span>{hasAired(episode) ? "" : "Airs "}{formatDate(episode.air_date)}</span>{/if}
        {#if episode.runtime}<span>{formatMinutes(episode.runtime)}</span>{/if}
        {#if watched}<span><i class="ri-checkbox-circle-fill" aria-hidden="true"></i>Watched</span>{/if}
      </div>
      <div class="episode-dialog-text">
        <p>{episode.overview || "No overview yet."}</p>
        {#if credits.length > 0}
          <dl>
            {#each credits as { label, names } (label)}
              <div><dt>{label}</dt><dd>{names}</dd></div>
            {/each}
          </dl>
        {/if}
      </div>
      <div class="episode-dialog-actions">
        <PlayButton face={episodeFace(title, listed)} disabled={!playable} onclick={() => onplay({ changeSource: false })} />
        {#if !connection.offline}
          <Button size="large" icon="ri-refresh-line" onclick={() => onplay({ changeSource: true })}>Change source</Button>
        {/if}
        {#if hasAired(episode)}
          <DownloadButton
            items={[downloads.find(title.media.id, "tv", listed.season, listed.number)]}
            noun="episode {listed.numberLabel}"
            size="large"
            onstart={ondownload}
          />
        {/if}
      </div>
    </div>

    <div class="episode-dialog-neighbours">
      {#if previous}{@render neighbour(previous, "Previous", "previous")}{/if}
      {#if next}{@render neighbour(next, "Next", "next")}{/if}
    </div>
  </div>
</Dialog>
