<script lang="ts">
  import SettingRow from "../settings/SettingRow.svelte";
  import { settings } from "../stores/settingsStore.svelte";
  import Button from "../ui/Button.svelte";
  import Popover from "../ui/Popover.svelte";
  import Select from "../ui/Select.svelte";
  import { formatBytes } from "../utils/format";
  import DownloadSizeSelect from "./DownloadSizeSelect.svelte";
  import { downloads } from "./downloadStore.svelte";
  import "../../styles/settings/settings-menu.css";
  import "../../styles/downloads/download-options.css";

  interface Props {
    /** left out while there is nothing to delete */
    ondeleteall?: () => void;
    /** bytes of the watched ones */
    watchedSize: number;
    ondeletewatched: () => void;
  }

  let { ondeleteall, watchedSize, ondeletewatched }: Props = $props();

  const NEXT_OPTIONS = [
    { id: 0, label: "Off" },
    { id: 1, label: "1" },
    { id: 3, label: "3" },
    { id: 5, label: "5" },
  ];

  const values = $derived(settings.values);

  function toggleDeleteWatched() {
    // so turning it on again later doesn't delete them
    if (values.delete_watched) downloads.keep(downloads.all.filter(({ to_delete }) => to_delete));
    settings.update({ delete_watched: !values.delete_watched });
  }
</script>

<div class="download-options">
  <Popover align="end" width="372px" role="dialog">
    {#snippet trigger({ open, toggle })}
      <Button size="small" icon="ri-equalizer-2-line" aria-haspopup="dialog" aria-expanded={open} onclick={toggle}>
        Options
      </Button>
    {/snippet}
    {#snippet children({ close })}
      <div class="setting-group">
        <SettingRow icon="ri-file-reduce-line" label="Download size">
          <DownloadSizeSelect size="small" />
        </SettingRow>
        <SettingRow icon="ri-stack-line" label="Keep next episodes">
          <Select
            size="small"
            label="Keep next episodes"
            options={NEXT_OPTIONS}
            value={values.keep_next_episodes}
            onchange={(count) => settings.update({ keep_next_episodes: count })}
          />
        </SettingRow>
        <SettingRow
          icon="ri-eye-line"
          label="Delete after watching"
          checked={values.delete_watched}
          onclick={toggleDeleteWatched}
        />
      </div>
      {#if ondeleteall}
        <div class="setting-group">
          {#if watchedSize > 0}
            <SettingRow
              icon="ri-check-double-line"
              label="Delete watched"
              onclick={() => {
                close();
                ondeletewatched();
              }}
            >
              <small>{formatBytes(watchedSize)}</small>
            </SettingRow>
          {/if}
          <SettingRow
            icon="ri-delete-bin-line"
            label="Delete all"
            danger
            onclick={() => {
              close();
              ondeleteall();
            }}
          />
        </div>
      {/if}
    {/snippet}
  </Popover>
</div>
