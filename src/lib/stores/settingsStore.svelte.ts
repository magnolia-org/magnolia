import { getSettings, saveSettings } from "../api/backend";
import type { Settings } from "../types/backend";

/** what applies until the saved settings are read */
const DEFAULTS: Settings = {
  external_player: "vlc",
  external_player_custom_path: "",
  remember_preferences: true,
  show_skip_prompts: true,
  autoplay_next_episode: true,
  hide_recommendations: false,
  offline_mode: false,
  download_size: "any",
  delete_watched: false,
  keep_next_episodes: 0,
  check_for_updates: true,
  hide_chapter_markers: false,
  subtitle_language: "",
  sync_subtitles: true,
  force_stereo_audio: false,
  video_scaling: "balanced",
  streaming_client: "builtin",
};

class SettingsStore {
  values = $state.raw<Settings>(DEFAULTS);
  readonly loaded = this.#load();
  #saving: Promise<void> = this.loaded;

  update(changes: Partial<Settings>) {
    this.values = { ...this.values, ...changes };
    // one after another, on top of what the backend holds, since it changes some settings itself
    this.#saving = this.#saving
      .then(async () => saveSettings({ ...(await getSettings()), ...changes }))
      .catch((error) => console.error("failed to save the settings:", error));
  }

  async #load() {
    try {
      this.values = { ...DEFAULTS, ...(await getSettings()) };
    } catch (error) {
      console.error("failed to load the settings:", error);
    }
  }
}

export const settings = new SettingsStore();
