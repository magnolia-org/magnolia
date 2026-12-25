import { listen } from "@tauri-apps/api/event";
import { checkForUpdate, downloadUpdate, installUpdate, openExternalUrl } from "../api/backend";
import type { AvailableUpdate } from "../types/backend";

type InstallStep = "offered" | "downloading" | "installing" | "failed";

class Updater {
  checkState = $state<"idle" | "checking" | "up-to-date" | "failed">("idle");
  available = $state.raw<AvailableUpdate | null>(null);
  step = $state<InstallStep>("offered");
  /** how much of the download is done, from 0 to 1 */
  progress = $state(0);

  /** true when there is an update */
  async check(): Promise<boolean> {
    if (this.available) return true;
    this.checkState = "checking";
    try {
      this.available = await checkForUpdate();
      this.checkState = this.available ? "idle" : "up-to-date";
    } catch (error) {
      console.error("failed to check for updates:", error);
      this.checkState = "failed";
    }
    return this.available !== null;
  }

  dismiss() {
    this.available = null;
    this.step = "offered";
  }

  async install() {
    this.progress = 0;
    this.step = "downloading";
    const stopListening = await listen<number>("update-download-progress", ({ payload }) => {
      this.progress = payload / 100;
    });
    try {
      await downloadUpdate();
      this.step = "installing";
      await installUpdate();
    } catch (error) {
      console.error("the update failed:", error);
      this.step = "failed";
    } finally {
      stopListening();
    }
  }

  async openReleasePage() {
    if (this.available) await openExternalUrl(this.available.page_url);
    this.dismiss();
  }
}

export const updater = new Updater();
