<script lang="ts">
  import { getImageUrl } from "../api/tmdb";
  import { mediaTitle } from "../utils/media";
  import type { Recommendation } from "./recommendations";
  import "../../styles/home/recommendation-picker.css";

  interface Props {
    /** starts the countdown over whenever it changes */
    shownKey: string;
    next: Recommendation;
    onprevious: () => void;
    onnext: () => void;
    onshuffle: () => void;
  }

  let { shownKey, next, onprevious, onnext, onshuffle }: Props = $props();
</script>

<nav class="recommendation-picker" aria-label="Recommendations">
  <button type="button" aria-label="Previous" title="Previous" onclick={onprevious}>
    <i class="ri-arrow-left-s-line" aria-hidden="true"></i>
  </button>
  <button type="button" class="up-next" onclick={onnext}>
    <img src={getImageUrl(next.item.backdrop_path, "w300")} alt="" />
    <span><strong>{mediaTitle(next.item)}</strong><small>Up next</small></span>
    <!-- the countdown itself moves on to the next one -->
    {#key shownKey}<span class="up-next-countdown" onanimationend={onnext}></span>{/key}
  </button>
  <button type="button" aria-label="Shuffle" title="Shuffle" onclick={onshuffle}>
    <i class="ri-refresh-line" aria-hidden="true"></i>
  </button>
</nav>
