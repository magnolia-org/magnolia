<script lang="ts">
  import { onMount } from "svelte";
  import { removeTorrent } from "../api/backend";
  import { MOVIE_TARGET, type EpisodeTarget } from "../title/playTarget";
  import type { TitleState } from "../title/titleState.svelte";
  import Button from "../ui/Button.svelte";
  import Notice from "../ui/Notice.svelte";
  import Skeleton from "../ui/Skeleton.svelte";
  import TitledDialog from "../ui/TitledDialog.svelte";
  import { mediaTitle } from "../utils/media";
  import { describeEpisodes, loadSavedTorrents, type SavedTorrent } from "./savedTorrents";
  import SavedTorrentRow from "./SavedTorrentRow.svelte";
  import SeasonCoverage from "./SeasonCoverage.svelte";

  interface Props {
    title: TitleState;
    /** lets the user pick a torrent for this episode */
    onfind: (target: EpisodeTarget) => void;
    onclose: () => void;
  }

  let { title, onfind, onclose }: Props = $props();

  /** null while loading */
  let torrents = $state.raw<SavedTorrent[] | null>(null);

  const isMovie = $derived(title.mediaType === "movie");

  onMount(load);

  async function load() {
    try {
      torrents = await loadSavedTorrents(title.media.id);
    } catch (error) {
      console.error("failed to load the saved torrents:", error);
      torrents = [];
    }
  }

  async function remove({ magnetLink }: SavedTorrent) {
    try {
      await removeTorrent(title.media.id, magnetLink);
    } catch (error) {
      console.error("failed to remove the torrent:", error);
    }
    await load();
  }
</script>

<TitledDialog
  title={isMovie ? "Torrent" : "Torrents"}
  subtitle={mediaTitle(title.details ?? title.media)}
  width={isMovie ? "720px" : "860px"}
  {onclose}
>
  {#if !torrents}
    <Skeleton height="76px" radius="18px" />
  {:else if isMovie}
    {#each torrents as torrent (torrent.magnetLink)}
      <SavedTorrentRow
        {torrent}
        use="The file used when you press Play"
        onreplace={() => onfind(MOVIE_TARGET)}
        onremove={() => remove(torrent)}
      />
    {:else}
      <Notice icon="ri-folder-download-line" title="No torrent yet" text="Magnolia remembers the one you pick, so Play starts right away.">
        <Button kind="main" icon="ri-search-line" onclick={() => onfind(MOVIE_TARGET)}>Find a torrent</Button>
      </Notice>
    {/each}
  {:else}
    <div class="season-coverages">
      {#each title.seasonNumbers as season (season)}
        {const episodes = $derived(title.episodesBySeason.get(season) ?? [])}
        {const inSeason = $derived(torrents.filter((torrent) => torrent.episodes.has(season)))}
        {const covered = $derived(new Set(inSeason.flatMap((torrent) => torrent.episodes.get(season)!)))}
        {const missing = $derived(episodes.filter(({ number }) => !covered.has(number)))}
        <SeasonCoverage {season} {episodes} {covered} noun="a torrent">
          {#snippet action()}
            {#if missing.length > 0}
              <Button
                size="small"
                kind={covered.size > 0 ? "main" : "plain"}
                icon="ri-search-line"
                onclick={() => onfind({ season, episode: missing[0]!.number })}
              >
                {covered.size > 0 ? `Find the missing ${missing.length}` : "Find a torrent"}
              </Button>
            {/if}
          {/snippet}
          {#each inSeason as torrent (torrent.magnetLink)}
            {const numbers = $derived(torrent.episodes.get(season)!)}
            <SavedTorrentRow
              {torrent}
              use={describeEpisodes(numbers)}
              onreplace={() => onfind({ season, episode: numbers[0]! })}
              onremove={() => remove(torrent)}
            />
          {/each}
          {#snippet row({ number })}
            {#if covered.has(number)}
              <span class="coverage-status"><i class="ri-checkbox-circle-fill" aria-hidden="true"></i>Ready</span>
            {:else}
              <span class="coverage-status replaced">No torrent</span>
              <span class="coverage-action">
                <Button size="small" icon="ri-search-line" onclick={() => onfind({ season, episode: number })}>
                  Find a torrent
                </Button>
              </span>
            {/if}
          {/snippet}
        </SeasonCoverage>
      {/each}
    </div>
  {/if}
</TitledDialog>
