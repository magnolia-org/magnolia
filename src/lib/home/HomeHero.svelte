<script lang="ts">
  import { fade } from "svelte/transition";
  import { genreTags } from "../api/genres";
  import { getImageUrl } from "../api/tmdb";
  import { emitAppEvent } from "../app/events";
  import { quickPlay } from "../player/startPlayback";
  import { myListStore } from "../stores/listStore";
  import { watchProgressStore } from "../stores/watchProgressStore";
  import TitleName from "../title/TitleName.svelte";
  import Button from "../ui/Button.svelte";
  import PlayButton from "../ui/PlayButton.svelte";
  import Score from "../ui/Score.svelte";
  import TagList from "../ui/TagList.svelte";
  import { titleKey } from "../utils/episodeKeys";
  import { formatDate } from "../utils/format";
  import { mediaTitle, mediaTypeOf } from "../utils/media";
  import { recommendationDeck as deck, type ShownRecommendation } from "./recommendationDeck.svelte";
  import RecommendationPicker from "./RecommendationPicker.svelte";
  import { flipPoster, swingAway, swingLine, turnBackdrop } from "./turnTransition";
  import "../../styles/title/title-hero.css";
  import "../../styles/home/home-hero.css";

  let { shown }: { shown: ShownRecommendation } = $props();

  const GROUND_FADE_MS = 500;
  // the old picture stays put underneath while the new one fades in over it
  const holdWhileCovered = (_node: Element) => ({ delay: GROUND_FADE_MS, duration: 0 });
  const MAX_GENRES = 3;

  const item = $derived(shown.item);
  const name = $derived(mediaTitle(item));
  const mediaType = $derived(mediaTypeOf(item));
  const releaseDate = $derived(item.release_date || item.first_air_date);
  const genres = $derived(genreTags(item.genre_ids).slice(0, MAX_GENRES));
  const inMyList = $derived($myListStore.some((entry) => entry.id === item.id && entry.media_type === mediaType));

  let starting = false;

  async function play() {
    if (starting) return;
    starting = true;
    await quickPlay(item, $watchProgressStore[titleKey(item.id, mediaType)] ?? null);
    starting = false;
  }
</script>

<!-- keyed by the showing, not the title. svelte would bring back a title that is still leaving, with a jump -->
<section class="home-hero" aria-label="Recommendations">
  {#key shown}
    <div
      class="home-hero-ground hero-ground"
      style:--ground={shown.groundColor}
      in:fade={{ duration: GROUND_FADE_MS }}
      out:holdWhileCovered
    >
      <div class="title-art">
        <img src={getImageUrl(item.backdrop_path, "w1280")} alt="" in:turnBackdrop />
      </div>
    </div>
  {/key}

  <div class="title-hero">
    <div class="title-poster">
      {#key shown}
        <img
          src={getImageUrl(item.poster_path, "w500")}
          alt="{name} poster"
          in:flipPoster={{}}
          out:flipPoster={{}}
        />
      {/key}
    </div>

    <div class="title-info">
      <div class="home-hero-text">
        {#key shown}
          <div out:swingAway>
            <div in:swingLine><TitleName {name} /></div>
            <p class="title-tagline home-hero-reason" in:swingLine={{ order: 1 }}>
              <i class="ri-sparkling-2-line" aria-hidden="true"></i>{shown.reason}
            </p>
            <div class="title-meta" in:swingLine={{ order: 2 }}>
              <Score value={item.vote_average} />
              {#if releaseDate}<span>{formatDate(releaseDate)}</span>{/if}
            </div>
            {#if genres.length > 0}
              <div class="title-text" in:swingLine|global={{ order: 3 }}>
                <TagList
                  tags={genres}
                  onselect={(genre) =>
                    emitAppEvent("viewAll", { title: genre.name, type: "all", category: "discover_by_genre", filterId: genre.id })}
                />
              </div>
            {/if}
            <p class="title-overview" in:swingLine={{ order: 4 }}>{item.overview}</p>
          </div>
        {/key}
      </div>
      <div class="title-actions">
        <PlayButton face={{ label: "Play" }} onclick={play} />
        <Button
          size="large"
          icon={inMyList ? "ri-check-line" : "ri-add-line"}
          onclick={() => myListStore.toggleItem({ ...item, media_type: mediaType })}
        >
          {inMyList ? "In My List" : "My List"}
        </Button>
        <Button
          size="large"
          icon="ri-information-line"
          label="More info"
          onclick={() => emitAppEvent("openMediaDetail", item)}
        />
      </div>
    </div>
  </div>

  {#if deck.next && deck.next.key !== shown.key}
    <RecommendationPicker
      shownKey={shown.key}
      next={deck.next}
      onprevious={() => deck.step(-1)}
      onnext={() => deck.step(1)}
      onshuffle={() => deck.shuffle()}
    />
  {/if}
</section>
