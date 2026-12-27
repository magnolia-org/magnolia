<script lang="ts">
  import { onMount } from "svelte";
  import { connection } from "../offline/connection.svelte";
  import { settings } from "../stores/settingsStore.svelte";
  import Button from "../ui/Button.svelte";
  import ProgressRing from "../ui/ProgressRing.svelte";
  import Toast from "../ui/Toast.svelte";
  import { updater } from "./updater.svelte";
  import "../../styles/updates/update-toast.css";

  // lets the app settle before asking github
  const STARTUP_DELAY_MS = 1000;

  const { step } = $derived(updater);
  const percent = $derived(Math.round(updater.progress * 100));
  const face = $derived.by(() => {
    if (!updater.available) return null;
    const { version, can_install: canInstall } = updater.available;
    return {
      downloading: { icon: "", title: "Downloading update", text: `Version ${version}` },
      installing: {
        icon: "ri-loader-4-line update-spinner",
        title: "Installing update",
        text: "Magnolia will restart soon",
      },
      failed: { icon: "ri-error-warning-line", title: "The update didn't work", text: "Check your connection" },
      offered: {
        icon: "ri-download-cloud-line",
        title: "Update available",
        text: `Version ${version} is ${canInstall ? "ready" : "in your package manager"}`,
      },
    }[step];
  });

  onMount(() => {
    const timer = setTimeout(async () => {
      await settings.loaded;
      if (settings.values.check_for_updates && !connection.offline) updater.check();
    }, STARTUP_DELAY_MS);
    return () => clearTimeout(timer);
  });
</script>

{#snippet progressRing()}
  <ProgressRing value={updater.progress} label="{percent}% downloaded" />
{/snippet}

{#if updater.available && face}
  <Toast icon={step === "downloading" ? progressRing : face.icon} title={face.title} text={face.text} width="380px">
    {#if step === "downloading"}
      <b class="update-percent">{percent}%</b>
    {:else if step !== "installing"}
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
  </Toast>
{/if}
