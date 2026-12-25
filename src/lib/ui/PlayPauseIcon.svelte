<script lang="ts">
  import { untrack } from "svelte";
  import { cubicInOut } from "svelte/easing";
  import { prefersReducedMotion, Tween } from "svelte/motion";
  import "../../styles/ui/play-pause-icon.css";

  interface Props {
    shape: "play" | "pause";
    /** starts as the other shape, for an icon that only appears once it changed */
    morphIn?: boolean;
  }

  let { shape, morphIn = false }: Props = $props();

  type Corners = [x: number, y: number][];

  const MORPH_MS = 220;
  // the triangle is cut in two down the middle, and each half turns into one of the bars
  const HALVES: { play: Corners; pause: Corners }[] = [
    { play: [[8.2, 5.8], [13.3, 8.9], [13.3, 15.1], [8.2, 18.2]], pause: [[6.8, 5.8], [8.4, 5.8], [8.4, 18.2], [6.8, 18.2]] },
    { play: [[13.3, 8.9], [18.4, 12], [18.4, 12], [13.3, 15.1]], pause: [[15.6, 5.8], [17.2, 5.8], [17.2, 18.2], [15.6, 18.2]] },
  ];

  /** 0 is play, 1 is pause */
  const target = $derived(shape === "pause" ? 1 : 0);
  const morph = new Tween(untrack(() => (morphIn ? 1 - target : target)), { easing: cubicInOut });

  $effect(() => {
    morph.set(target, { duration: prefersReducedMotion.current ? 0 : MORPH_MS });
  });

  const path = $derived(
    HALVES.map(({ play, pause }) => {
      const corners = play.map(([x, y], index) => {
        const [toX, toY] = pause[index]!;
        return `${x + (toX - x) * morph.current} ${y + (toY - y) * morph.current}`;
      });
      return `M${corners.join("L")}Z`;
    }).join(""),
  );
</script>

<i class="play-pause-icon" aria-hidden="true">
  <svg viewBox="0 0 24 24"><path d={path} /></svg>
</i>
