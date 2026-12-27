<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { openExternalUrl } from "../api/backend";
  import { navigation } from "../app/navigation.svelte";
  import DownloadButton from "../downloads/DownloadButton.svelte";
  import { downloads } from "../downloads/downloadStore.svelte";
  import { connection } from "../offline/connection.svelte";
  import { playback } from "../player/playbackSession.svelte";
  import Scroller from "../ui/Scroller.svelte";
  import SubtitlePackDialog from "../torrents/SubtitlePackDialog.svelte";
  import TorrentsDialog from "../torrents/TorrentsDialog.svelte";
  import type { TitleIntent } from "../types/navigation";
  import type { MediaItem, MediaType } from "../types/tmdb";
  import Button from "../ui/Button.svelte";
  import MediaTile from "../ui/MediaTile.svelte";
  import MenuButton, { type MenuItem } from "../ui/MenuButton.svelte";
  import Notice from "../ui/Notice.svelte";
  import Scrollbar from "../ui/Scrollbar.svelte";
  import SearchField from "../ui/SearchField.svelte";
  import SegmentedControl from "../ui/SegmentedControl.svelte";
  import Tabs from "../ui/Tabs.svelte";
  import { pushEscapeHandler } from "../utils/escapeStack";
  import { episodeCode } from "../utils/media";
  import { screenFade } from "../utils/screenTransition";
  import { scrollHoverGuard } from "../utils/scrollHoverGuard";
  import { titleCredits } from "./credits";
  import EpisodeDialog from "./EpisodeDialog.svelte";
  import type { ListedEpisode } from "./episodes";
  import { trackLoadingPose } from "./loadingPose";
  import PeopleRow from "./PeopleRow.svelte";
  import { mainFace, mainTarget, MOVIE_TARGET, resumeEpisode, type EpisodeTarget } from "./playTarget";
  import RatingsGrid from "./RatingsGrid.svelte";
  import SeasonList from "./SeasonList.svelte";
  import SourceDialogs from "./SourceDialogs.svelte";
  import { SourcePicker } from "./sourcePicker.svelte";
  import TitleBodySkeleton from "./TitleBodySkeleton.svelte";
  import TitleFacts from "./TitleFacts.svelte";
  import TitleHero from "./TitleHero.svelte";
  import type { TitleTab, TitleView } from "./titleView.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/title/title-page.css";
  import "../../styles/title/loading-pose.css";

  interface Props {
    /** a new title mounts a new page, so this never changes */
    media: MediaItem & { media_type: MediaType };
    view: TitleView;
    intent: TitleIntent | null;
    scrolled?: boolean;
  }

  let { media, view, intent, scrolled = $bindable(false) }: Props = $props();

  const title = untrack(() => view.title);
  const picker = new SourcePicker(title);

  let page = $state.raw<HTMLElement>()!;
  let episodeView = $state<"list" | "ratings">("list");
  let episodeQuery = $state("");
  let selectedEpisode = $state.raw<ListedEpisode | null>(null);
  let openManager = $state<"torrents" | "subtitles" | null>(null);

  const details = $derived(title.details);
  const isMovie = $derived(title.mediaType === "movie");
  const credits = $derived(details && titleCredits(details));
  const recommendations = $derived(title.recommendations());
  const tabs = $derived<{ id: TitleTab; label: string }[]>([
    ...(title.seasonNumbers.length > 0 ? [{ id: "seasons" as const, label: "Seasons" }] : []),
    { id: "cast", label: "Cast & Crew" },
    { id: "details", label: "Details" },
  ]);
  const tab = $derived(view.tab ?? tabs[0]!.id);

  /** episodes of any season that are neither downloaded nor on their way */
  const notDownloaded = $derived(
    title.airedEpisodes.filter(({ season, number }) => !downloads.find(media.id, "tv", season, number)),
  );
  const canDownloadShow = $derived(!connection.offline && title.seasonsLoaded && notDownloaded.length > 0);

  const menuItems = $derived<MenuItem[]>([
    ...(canDownloadShow
      ? [
          {
            label: notDownloaded.length < title.airedEpisodes.length ? "Download the rest" : "Download series",
            icon: "ri-download-2-line",
            run: () => downloadEpisodes(notDownloaded),
          },
        ]
      : []),
    { label: "Manage torrents", icon: "ri-folder-download-line", run: () => (openManager = "torrents") },
    ...(connection.offline
      ? []
      : [{ label: "Change source", icon: "ri-refresh-line", run: () => play(mainTarget(title), { changeSource: true }) }]),
    ...(isMovie
      ? []
      : [{ label: "Subtitle packs", icon: "ri-closed-captioning-line", run: () => (openManager = "subtitles") } as const]),
    ...(connection.offline
      ? []
      : [{ label: "View on TMDB", icon: "ri-external-link-line", divided: true, run: openTmdbPage }]),
  ]);

  // the page takes the loading pose while its title loads, and holds it behind the video
  const inLoadingPose = $derived(playback.concerns(media.id, media.media_type));
  const loading = $derived(inLoadingPose ? playback.loading : null);
  // the page stays where it is scrolled to, and the pose comes down to what is on screen
  let poseTop = $state(0);
  let belowTop = $state(false);

  $effect.pre(() => {
    if (inLoadingPose) poseTop = page.scrollTop;
  });
  $effect(() => {
    scrolled = belowTop && !inLoadingPose;
  });
  $effect(() => {
    if (loading) return pushEscapeHandler(() => playback.close());
  });

  const nowPlaying = $derived.by(() => {
    if (!loading) return "";
    if (!loading.season || !loading.episode) return details?.tagline ?? "";
    const { season, episode } = loading;
    const listed = title.episodesBySeason.get(season)?.find(({ number }) => number === episode);
    return `${episodeCode(season, listed?.numberLabel ?? episode)} ${listed?.name ?? ""}`;
  });

  onMount(() => {
    page.scrollTop = view.scrollTop;
    if (!title.details || (title.outdated && !connection.offline)) title.load();
    return connection.onReturn(() => title.outdated && title.load());
  });

  $effect(() => {
    // saved progress decides what resume plays, so look again whenever it changes
    void title.titleProgress;
    if (details) title.refreshResume();
  });

  $effect(() => {
    if (details && intent) untrack(followIntent);
  });

  async function followIntent() {
    const next = navigation.takeIntent();
    if (next?.kind === "changeSource") {
      play({ season: next.season ?? 0, episode: next.episode ?? 0 }, { changeSource: true });
    } else if (next?.kind === "download") {
      download(next.episodes);
    } else if (next?.kind === "play") {
      const target = await title.findResumeTarget(next.progress).catch(() => null);
      play(isMovie ? MOVIE_TARGET : resumeEpisode(target));
    }
  }

  function followScroll() {
    view.scrollTop = page.scrollTop;
    belowTop = page.scrollTop > 0;
    // a growing window can leave less to scroll
    if (inLoadingPose) poseTop = page.scrollTop;
  }

  function play(target: EpisodeTarget, options?: { changeSource: boolean }) {
    selectedEpisode = null;
    openManager = null;
    picker.play(target, options);
  }

  function download(targets: EpisodeTarget[]) {
    selectedEpisode = null;
    picker.download(targets);
  }

  function downloadEpisodes(episodes: ListedEpisode[]) {
    download(episodes.map(({ season, number }) => ({ season, episode: number })));
  }

  function openTmdbPage() {
    openExternalUrl(`https://www.themoviedb.org/${title.mediaType}/${media.id}`).catch((error) =>
      console.error("failed to open tmdb:", error),
    );
  }
</script>

<div
  class={[
    "title-page hero-ground app-surface",
    {
      "loading-pose": inLoadingPose,
      failed: loading?.stage === "error",
      "behind-video": playback.isWatching,
    },
  ]}
  style:--ground={title.groundColor}
  style:--pose-top="{poseTop}px"
  bind:this={page}
  onscroll={followScroll}
  {@attach scrollHoverGuard}
  {@attach trackLoadingPose}
  transition:screenFade|global
>
  <TitleHero
    media={{ ...media, ...details }}
    mediaType={title.mediaType}
    ready={details !== null || (title.failed && connection.offline)}
    disabled={!title.playable}
    note={title.playable ? undefined : "Not downloaded, needs a connection"}
    face={mainFace(title)}
    {loading}
    {nowPlaying}
    onplay={() => play(mainTarget(title))}
    onback={() => navigation.back()}
  >
    <Button size="large" icon={title.inMyList ? "ri-check-line" : "ri-add-line"} onclick={() => title.toggleMyList()}>
      {title.inMyList ? "In My List" : "My List"}
    </Button>
    {#if isMovie && details}
      <DownloadButton
        items={[downloads.find(media.id, "movie", MOVIE_TARGET.season, MOVIE_TARGET.episode)]}
        noun="this movie"
        size="large"
        onstart={() => download([MOVIE_TARGET])}
      />
    {/if}
    {#if title.playable}<MenuButton label="More options" items={menuItems} />{/if}
  </TitleHero>

  <div class="title-body" inert={inLoadingPose}>
    {#if details && credits}
      <div class="title-bar">
        <Tabs {tabs} bind:active={() => tab, (id) => (view.tab = id)} />
        {#if tab === "seasons"}
          <div class="title-tools">
            <SearchField placeholder="Search episodes" bind:value={episodeQuery} />
            <SegmentedControl
              options={[
                { id: "list", label: "List view", icon: "ri-list-check" },
                { id: "ratings", label: "Ratings view", icon: "ri-grid-fill" },
              ]}
              bind:value={episodeView}
            />
          </div>
        {/if}
      </div>

      {#if tab === "seasons" && episodeView === "list"}
        <SeasonList
          {title}
          query={episodeQuery}
          bind:chosenSeason={view.season}
          onselect={(listed) => (selectedEpisode = listed)}
          ondownload={downloadEpisodes}
        />
      {:else if tab === "seasons"}
        <RatingsGrid {title} query={episodeQuery} onselect={(listed) => (selectedEpisode = listed)} />
      {:else if tab === "cast"}
        <PeopleRow heading="Cast" people={credits.cast} />
        <PeopleRow heading="Crew" people={credits.crew} />
      {:else}
        <TitleFacts {details} />
      {/if}

      {#if recommendations.length > 0}
        <section class="title-row title-recommendations">
          <h2>More like this</h2>
          <Scroller>
            {#each recommendations as item (item.id)}<MediaTile {item} />{/each}
          </Scroller>
        </section>
      {/if}
    {:else if title.failed && !connection.offline}
      <Notice icon="ri-wifi-off-line" title="Couldn't load this title" text="Check your connection, then try again.">
        <Button icon="ri-refresh-line" onclick={() => title.load()}>Try again</Button>
      </Notice>
    {:else if !title.failed}
      <TitleBodySkeleton mediaType={title.mediaType} />
    {/if}
  </div>
</div>

{#if !inLoadingPose}
  <div class="title-scrollbar"><Scrollbar scroller={page} /></div>
{/if}

{#if selectedEpisode}
  {const { season, number } = $derived(selectedEpisode)}
  <EpisodeDialog
    {title}
    listed={selectedEpisode}
    onselect={(listed) => (selectedEpisode = listed)}
    onplay={(options) => play({ season, episode: number }, options)}
    ondownload={() => download([{ season, episode: number }])}
    onclose={() => (selectedEpisode = null)}
  />
{/if}

<SourceDialogs {title} {picker} />

{#if openManager === "torrents"}
  <TorrentsDialog
    {title}
    onfind={(target) => play(target, { changeSource: true })}
    onclose={() => (openManager = null)}
  />
{:else if openManager === "subtitles"}
  <SubtitlePackDialog {title} onclose={() => (openManager = null)} />
{/if}
