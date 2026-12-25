import { checkExternalPlayer, openInExternalPlayer } from "../api/backend";
import { settings } from "../stores/settingsStore.svelte";

const PLAYER_NAMES = { mpv: "mpv", vlc: "VLC", custom: "Your player" };

/** hands the stream to another program */
export class ExternalPlayback {
  /** while true the app only offers to come back */
  active = $state(false);
  problem = $state<string | null>(null);

  /** true when the other player took over */
  async open(streamUrl: string, title: string): Promise<boolean> {
    const { external_player: player, external_player_custom_path: customPath } = settings.values;
    this.problem = null;
    try {
      if (await checkExternalPlayer(player, customPath)) {
        await openInExternalPlayer(player, streamUrl, title, customPath);
        this.active = true;
      } else {
        this.problem = player === "custom"
          ? "The program you chose can't be found. Pick another one in the settings."
          : `${PLAYER_NAMES[player]} isn't installed, or Magnolia can't find it.`;
      }
    } catch (error) {
      console.error("failed to open the external player:", error);
      this.problem = `${PLAYER_NAMES[player]} couldn't be opened.`;
    }
    return this.active;
  }
}
