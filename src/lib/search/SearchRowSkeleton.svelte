<script lang="ts">
  import Skeleton from "../ui/Skeleton.svelte";
  import "../../styles/search/search-row.css";

  let { order }: { order: number } = $props();

  const TITLE_WIDTHS = ["178px", "150px", "214px", "132px", "196px", "164px", "186px"];
</script>

<div class="search-row" aria-hidden="true">
  <Skeleton width="36px" height="52px" radius="7px" {order} />
  <span class="search-row-text loading-text">
    <Skeleton width={TITLE_WIDTHS[order % TITLE_WIDTHS.length]} height="12px" radius="5px" {order} />
    <Skeleton width="80px" height="10px" radius="5px" {order} />
  </span>
</div>
