<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { prefersReducedMotion } from "svelte/motion";
  import { settings } from "../stores/settingsStore.svelte";
  import Button from "../ui/Button.svelte";
  import ProgressRing from "../ui/ProgressRing.svelte";
  import { updater } from "./updater.svelte";
  import "../../styles/ui/base.css";
  import "../../styles/updates/update-toast.css";

  // lets the app settle before asking github
  const STARTUP_DELAY_MS = 1000;

  const { step } = $derived(updater);
  const percent = $derived(Math.round(updater.progress * 100));

  onMount(() => {
    const timer = setTimeout(async () => {
      await settings.loaded;
      if (settings.values.check_for_updates) updater.check();
    }, STARTUP_DELAY_MS);
    return () => clearTimeout(timer);
  });
</script>

{#if updater.available}
  <div
    class="update-toast app-surface"
    role="status"
    transition:fly={{ x: prefersReducedMotion.current ? 0 : 40, duration: 260 }}
  >
    {#if step === "downloading"}
      <ProgressRing value={updater.progress} label="{percent}% downloaded" />
      <div><strong>Downloading update</strong><p>Version {updater.available.version}</p></div>
      <b>{percent}%</b>
    {:else if step === "installing"}
      <i class="ri-loader-4-line update-spinner" aria-hidden="true"></i>
      <div><strong>Installing update</strong><p>Magnolia will restart soon</p></div>
    {:else}
      <i class={step === "failed" ? "ri-error-warning-line" : "ri-download-cloud-line"} aria-hidden="true"></i>
      <div>
        <strong>{step === "failed" ? "The update didn't work" : "Update available"}</strong>
        <p>
          {#if step === "failed"}Check your connection{:else if !updater.available.can_install}Version {updater.available.version} is
            in your package manager{:else}Version {updater.available.version} is ready{/if}
        </p>
      </div>
      <div class="update-actions">
        <Button size="small" onclick={() => updater.dismiss()}>Later</Button>
        {#if !updater.available.can_install}
          <Button size="small" kind="main" onclick={() => updater.openReleasePage()}>See what's new</Button>
        {:else}
          <Button size="small" kind="main" onclick={() => updater.install()}>
            {step === "failed" ? "Try again" : "Install"}
          </Button>
        {/if}
      </div>
    {/if}
  </div>
{/if}
