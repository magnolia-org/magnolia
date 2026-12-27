<script lang="ts">
  import { fade } from "svelte/transition";
  import SettingRow from "../settings/SettingRow.svelte";
  import { settings } from "../stores/settingsStore.svelte";
  import Button from "../ui/Button.svelte";
  import Popover from "../ui/Popover.svelte";
  import { connection } from "./connection.svelte";
  import "../../styles/offline/offline-menu.css";

  const FADE_MS = 150;
</script>

{#if connection.offline}
  <div class="offline-menu titlebar-menu" transition:fade={{ duration: FADE_MS }}>
    <Popover align="end" width="300px" role="dialog">
      {#snippet trigger({ open, toggle })}
        <Button size="small" icon="ri-wifi-off-line" aria-haspopup="dialog" aria-expanded={open} onclick={toggle}>
          Offline
        </Button>
      {/snippet}
      {#snippet children()}
        {#if !connection.chosen}
          <header>
            <h3>No connection</h3>
            <Button size="small" icon="ri-refresh-line" disabled={connection.checking} onclick={() => connection.check()}>
              Try again
            </Button>
          </header>
        {/if}
        <div class="setting-group">
          <SettingRow
            icon="ri-plane-line"
            label="Offline mode"
            checked={connection.chosen}
            onclick={() => settings.update({ offline_mode: !connection.chosen })}
          />
        </div>
      {/snippet}
    </Popover>
  </div>
{/if}
