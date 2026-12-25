<script lang="ts">
  import Skeleton from "../ui/Skeleton.svelte";
  import "../../styles/title/seasons.css";

  let { order }: { order: number } = $props();
</script>

<div class="episode-row skeleton-row" aria-hidden="true">
  <Skeleton height="112px" radius="10px" {order} />
  <div class="episode-text-skeleton">
    <Skeleton width="38%" height="18px" {order} />
    <Skeleton width="92%" height="12px" {order} />
    <Skeleton width="64%" height="12px" {order} />
  </div>
  <span class="episode-date aired"><Skeleton width="84px" height="12px" {order} /></span>
  <Skeleton width="30px" height="12px" {order} />
  <Skeleton width="42px" height="14px" {order} />
</div>
