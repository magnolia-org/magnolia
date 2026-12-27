<script lang="ts">
  import { quickPlay } from "../player/startPlayback";
  import { playFace } from "../title/playTarget";
  import { watchedFraction } from "../title/episodes";
  import ArtTile from "../ui/ArtTile.svelte";
  import { formatMinutes } from "../utils/format";
  import { episodeCode, mediaTitle } from "../utils/media";
  import { countLabel, type OfflineTitle } from "./library.svelte";

  let { title }: { title: OfflineTitle } = $props();

  const { media, mediaType, next, progress } = $derived(title);
  const face = $derived(playFace(progress, mediaType === "movie" ? "" : episodeCode(next.season, next.episode)));
  const resumes = $derived(face.label === "Resume");
  const about = $derived.by(() => {
    if (resumes) return face.detail;
    return mediaType === "movie" && media.runtime ? formatMinutes(media.runtime) : countLabel(title);
  });
</script>

<ArtTile {media} fluid watched={resumes ? watchedFraction(progress) : 0}>
  {about}
  {#snippet actions()}
    <button
      type="button"
      class="media-tile-play"
      title={face.label}
      aria-label="{face.label} {mediaTitle(media)}"
      onclick={() => quickPlay(media, null)}
    >
      <i class="ri-play-fill" aria-hidden="true"></i>
    </button>
  {/snippet}
</ArtTile>
