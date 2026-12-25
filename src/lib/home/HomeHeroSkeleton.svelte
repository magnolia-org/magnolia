<script lang="ts">
  import Skeleton from "../ui/Skeleton.svelte";
  import "../../styles/title/title-hero.css";
  import "../../styles/home/home-hero.css";
</script>

<section class="home-hero" aria-hidden="true">
  <div class="title-hero">
    <Skeleton width="232px" height="348px" radius="16px" />
    <div class="title-info">
      <Skeleton width="420px" height="54px" radius="14px" order={1} />
      <div class="title-text-skeleton">
        <Skeleton width="240px" height="16px" order={2} />
        <Skeleton width="180px" height="16px" order={3} />
        <Skeleton width="280px" height="33px" radius="17px" order={4} />
        {#each ["96%", "92%", "60%"] as width, i (i)}<Skeleton {width} height="14px" order={i + 5} />{/each}
      </div>
      <div class="title-actions">
        <Skeleton width="122px" height="58px" radius="18px" order={8} />
        <Skeleton width="122px" height="58px" radius="18px" order={9} />
        <Skeleton width="58px" height="58px" radius="18px" order={10} />
      </div>
    </div>
  </div>
</section>
