<script lang="ts">
  import { getVersion } from "@tauri-apps/api/app";
  import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
  import { downloads } from "../downloads/downloadStore.svelte";
  import { extensions } from "../extensions/extensionStore.svelte";
  import { openModal, type ModalName } from "../stores/modalStore";
  import { settings } from "../stores/settingsStore.svelte";
  import type { Settings } from "../types/backend";
  import Button from "../ui/Button.svelte";
  import Popover from "../ui/Popover.svelte";
  import Select from "../ui/Select.svelte";
  import { SUBTITLE_LANGUAGE_OPTIONS } from "../utils/languages";
  import { isLinux } from "../utils/platform";
  import SettingRow from "./SettingRow.svelte";
  import "../../styles/settings/settings-menu.css";

  const PLAYERS: { id: Settings["external_player"]; label: string }[] = [
    { id: "mpv", label: "mpv" },
    { id: "vlc", label: "VLC" },
    { id: "custom", label: "Other" },
  ];
  const BUILT_IN_CLIENT = { id: "builtin", label: "Built-in" };

  let open = $state(false);

  const values = $derived(settings.values);
  const clients = $derived([
    BUILT_IN_CLIENT,
    ...extensions
      .ofType("debrid")
      .filter(({ enabled }) => enabled)
      .map(({ id, manifest }) => ({ id, label: manifest.debrid_name || manifest.name })),
  ]);
  // the chosen extension may be gone or off by now
  const client = $derived(clients.find(({ id }) => id === values.streaming_client) ?? BUILT_IN_CLIENT);
  const customPlayer = $derived(values.external_player_custom_path.split(/[\\/]/).at(-1));

  $effect(() => {
    if (open) extensions.load();
  });

  async function pickCustomPlayer() {
    const path = await openFileDialog({ multiple: false, title: "Choose a video player" });
    if (path) settings.update({ external_player_custom_path: path });
  }

  type SwitchSetting = { [Key in keyof Settings]: Settings[Key] extends boolean ? Key : never }[keyof Settings];

  function flip(setting: SwitchSetting) {
    settings.update({ [setting]: !values[setting] });
  }

  function leaveTo(modal: ModalName) {
    open = false;
    openModal(modal);
  }
</script>

{#snippet arrow()}<i class="ri-arrow-right-s-line" aria-hidden="true"></i>{/snippet}

<div class="settings-menu titlebar-menu">
  <div class={["settings-dim", { visible: open }]}></div>
  <Popover bind:open align="end" width="404px" role="dialog">
    {#snippet trigger({ toggle })}
      <Button
        kind="bare"
        icon="ri-settings-3-line"
        label="Settings"
        aria-haspopup="dialog"
        aria-expanded={open}
        onclick={toggle}
      />
    {/snippet}
    {#snippet children()}
      <h3>Playback</h3>
      <div class="setting-group">
        <SettingRow icon="ri-cloud-line" label="Streaming client">
          <Select
            size="small"
            label="Streaming client"
            options={clients}
            value={client.id}
            onchange={(id) => settings.update({ streaming_client: id })}
          />
        </SettingRow>
        <SettingRow icon="ri-external-link-line" label="External player">
          <Select
            size="small"
            label="External player"
            options={PLAYERS}
            value={values.external_player}
            onchange={(id) => settings.update({ external_player: id })}
          />
        </SettingRow>
        {#if values.external_player === "custom"}
          <SettingRow icon="ri-folder-open-line" label={customPlayer || "No player chosen"}>
            <Button size="small" onclick={pickCustomPlayer}>{customPlayer ? "Change" : "Choose"}</Button>
          </SettingRow>
        {/if}
        <SettingRow
          icon="ri-skip-right-line"
          label="Autoplay next episode"
          checked={values.autoplay_next_episode}
          onclick={() => flip("autoplay_next_episode")}
        />
        <SettingRow
          icon="ri-speed-line"
          label="Offer to skip intros and outros"
          checked={values.show_skip_prompts}
          onclick={() => flip("show_skip_prompts")}
        />
      </div>

      <h3>Audio and subtitles</h3>
      <div class="setting-group">
        <SettingRow icon="ri-closed-captioning-line" label="Subtitle language">
          <Select
            size="small"
            label="Subtitle language"
            options={SUBTITLE_LANGUAGE_OPTIONS}
            value={values.subtitle_language}
            onchange={(id) => settings.update({ subtitle_language: id })}
          />
        </SettingRow>
        <SettingRow
          icon="ri-voiceprint-line"
          label="Sync subtitles with speech"
          checked={values.sync_subtitles}
          onclick={() => flip("sync_subtitles")}
        />
        <SettingRow
          icon="ri-history-line"
          label="Remember audio and subtitles"
          checked={values.remember_preferences}
          onclick={() => flip("remember_preferences")}
        />
      </div>

      <h3>App</h3>
      <div class="setting-group">
        <SettingRow
          icon="ri-plane-line"
          label="Offline mode"
          checked={values.offline_mode}
          onclick={() => flip("offline_mode")}
        />
        <SettingRow
          icon="ri-sparkling-2-line"
          label="Show recommendations"
          checked={!values.hide_recommendations}
          onclick={() => flip("hide_recommendations")}
        />
        <SettingRow
          icon="ri-refresh-line"
          label={isLinux ? "Tell me about new versions" : "Check for updates on startup"}
          checked={values.check_for_updates}
          onclick={() => flip("check_for_updates")}
        />
      </div>

      <div class="setting-group">
        <SettingRow icon="ri-folder-download-line" label="Downloads" onclick={() => leaveTo("downloads")}>
          <small>{downloads.finished.length || ""}{@render arrow()}</small>
        </SettingRow>
        <SettingRow icon="ri-puzzle-line" label="Extensions" onclick={() => leaveTo("extensions")}>
          <small>{extensions.installed.length || ""}{@render arrow()}</small>
        </SettingRow>
        <SettingRow icon="ri-information-line" label="About Magnolia" onclick={() => leaveTo("about")}>
          <small>{#await getVersion() then version}{version}{/await}{@render arrow()}</small>
        </SettingRow>
      </div>
    {/snippet}
  </Popover>
</div>
