<script lang="ts">
  import type { Snippet } from "svelte";
  import { getImageUrl } from "../api/tmdb";
  import { emitAppEvent } from "../app/events";
  import { navigation } from "../app/navigation.svelte";
  import { playback } from "../player/playbackSession.svelte";
  import type { PlaybackLoading } from "../types/player";
  import type { MediaDetails, MediaType } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import ClampedText from "../ui/ClampedText.svelte";
  import KeyHint from "../ui/KeyHint.svelte";
  import PlayButton, { type PlayFace } from "../ui/PlayButton.svelte";
  import Score from "../ui/Score.svelte";
  import Skeleton from "../ui/Skeleton.svelte";
  import TagList from "../ui/TagList.svelte";
  import { fadeInImage } from "../utils/fadeInImage";
  import { formatDate, formatMinutes, plural } from "../utils/format";
  import { mediaTitle } from "../utils/media";
  import TitleName from "./TitleName.svelte";
  import "../../styles/title/title-hero.css";

  interface Props {
    /** a list item is enough to start with, the rest fills in once the details arrive */
    media: MediaDetails;
    mediaType: MediaType;
    ready: boolean;
    face: PlayFace;
    /** set while this title loads, which turns the hero into the loading screen */
    loading: PlaybackLoading | null;
    /** what is about to play, shown above the button. empty while nothing is */
    nowPlaying: string;
    /** a line below the buttons, about why it can't be played */
    note?: string;
    disabled?: boolean;
    onplay: () => void;
    onback: () => void;
    children?: Snippet;
  }

  let { media, mediaType, ready, face, loading, nowPlaying, note, disabled = false, onplay, onback, children }: Props = $props();

  const CHANGE_SOURCE_FACE: PlayFace = { label: "Choose another source", icon: "ri-search-line" };

  const name = $derived(mediaTitle(media));
  const releaseDate = $derived(media.release_date || media.first_air_date);
  const error = $derived(loading?.stage === "error" ? loading.error : null);

  function changeSource({ media, season, episode }: PlaybackLoading) {
    playback.close();
    navigation.openTitle(media, { kind: "changeSource", season, episode });
  }

  function handlePlay() {
    if (!loading) onplay();
    else if (error) changeSource(loading);
    else playback.close();
  }
</script>

<div class="title-art">
  {#if media.backdrop_path}<img src={getImageUrl(media.backdrop_path, "w1280")} alt="" {@attach fadeInImage} />{/if}
</div>

<div class="title-back">
  <Button kind="bare" icon="ri-arrow-left-line" onclick={() => (error ? playback.close() : onback())}>
    Back <KeyHint key="Esc" />
  </Button>
</div>

<header class="title-hero">
  <div class="title-poster">
    {#if media.poster_path}<img src={getImageUrl(media.poster_path, "w500")} alt="{name} poster" {@attach fadeInImage} />{/if}
  </div>

  <div class="title-info">
    <TitleName {name} />

    <div class="title-text">
      {#if ready}
        {#if media.tagline}<p class="title-tagline">{media.tagline}</p>{/if}
        <div class="title-meta">
          <Score value={media.vote_average} />
          {#if releaseDate}<span>{formatDate(releaseDate)}</span>{/if}
          {#if media.runtime}<span>{formatMinutes(media.runtime)}</span>{/if}
          {#if media.number_of_seasons}<span>{plural(media.number_of_seasons, "Season")}</span>{/if}
        </div>
        {#if media.genres?.length}
          <TagList
            tags={media.genres}
            onselect={(genre) =>
              emitAppEvent("viewAll", { title: genre.name, type: "all", category: "discover_by_genre", filterId: genre.id })}
          />
        {/if}
        {#if media.overview}<div class="title-overview"><ClampedText text={media.overview} /></div>{/if}
      {:else}
        <div class="title-text-skeleton">
          <Skeleton width="240px" height="16px" />
          <Skeleton width="300px" height="16px" order={1} />
          <Skeleton width="280px" height="33px" radius="17px" order={2} />
          {#each ["96%", "92%", "95%", "60%"] as width, i (i)}
            <Skeleton {width} height="14px" order={i + 3} />
          {/each}
        </div>
      {/if}
    </div>

    <div class="title-actions">
      <PlayButton
        face={error ? CHANGE_SOURCE_FACE : face}
        loading={error ? null : loading}
        disabled={disabled && !loading}
        onclick={handlePlay}
      />
      {#if loading && error}
        <Button size="large" icon="ri-refresh-line" onclick={loading.retry}>Try again</Button>
      {:else}
        <div class="title-more-actions">{@render children?.()}</div>
      {/if}
    </div>
    {#if note}<p class="title-note"><i class="ri-wifi-off-line" aria-hidden="true"></i>{note}</p>{/if}

    <div class={["title-status", { episode: loading?.episode }]} role="status">
      {nowPlaying}
      {#if error}
        <span class="warning"><i class="ri-error-warning-line" aria-hidden="true"></i>{error}</span>
      {/if}
    </div>
  </div>
</header>
