<script lang="ts">
  import { downloads } from "../downloads/downloadStore.svelte";
  import Toast from "../ui/Toast.svelte";
  import { plural } from "../utils/format";
  import { connection } from "./connection.svelte";

  const VISIBLE_MS = 4000;

  let visible = $state(false);
  let wasLost = false;

  const continuing = $derived(downloads.running.length);

  $effect(() => {
    const { lost, chosen } = connection;
    const isBack = wasLost && !lost && !chosen;
    wasLost = lost;
    visible = isBack;
    if (!isBack) return;
    const timer = setTimeout(() => (visible = false), VISIBLE_MS);
    return () => clearTimeout(timer);
  });
</script>

{#if visible}
  <Toast
    icon="ri-wifi-line"
    title="Back online"
    text={continuing > 0 ? `${plural(continuing, "download")} continuing...` : undefined}
  />
{/if}
