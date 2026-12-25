<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { openExternalUrl } from "../api/backend";
  import { updater } from "../updates/updater.svelte";
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import CoverWall from "./CoverWall.svelte";
  import "../../styles/about/about-dialog.css";

  let { onclose }: { onclose: () => void } = $props();

  const REPOSITORY_URL = "https://github.com/magnolia-org/magnolia";
  const CHECK_LABELS = {
    idle: "Check for updates",
    checking: "Checking",
    "up-to-date": "You're up to date",
    failed: "Couldn't check, try again",
  };

  async function checkForUpdate() {
    // the update has a toast of its own
    if (await updater.check()) onclose();
  }
</script>

<Dialog label="About Magnolia" width="440px" {onclose}>
  <div class="about-dialog">
    <CoverWall />
    <div class="about-logo"></div>
    <h2>Magnolia</h2>
    <p>{#await getVersion() then version}Version {version}{/await}&nbsp;</p>
    <div class="about-actions">
      <Button
        icon={updater.checkState === "up-to-date" ? "ri-check-line" : "ri-refresh-line"}
        disabled={updater.checkState === "checking"}
        onclick={checkForUpdate}
      >
        {CHECK_LABELS[updater.checkState]}
      </Button>
      <Button icon="ri-github-fill" onclick={() => openExternalUrl(REPOSITORY_URL)}>GitHub</Button>
    </div>
  </div>
</Dialog>
