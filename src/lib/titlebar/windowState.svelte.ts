import { getCurrentWindow } from "@tauri-apps/api/window";

/** what the system does to the window from outside the page */
export class WindowState {
  maximized = $state(false);
  fullscreen = $state(false);
  focused = $state(true);

  #window = getCurrentWindow();

  /** returns a function that stops */
  watch() {
    this.#readSize();
    const listening = [
      this.#window.onResized(() => this.#readSize()),
      this.#window.onFocusChanged(({ payload }) => (this.focused = payload)),
    ];
    return () => listening.forEach(async (stop) => (await stop)());
  }

  async #readSize() {
    [this.maximized, this.fullscreen] = await Promise.all([this.#window.isMaximized(), this.#window.isFullscreen()]);
  }
}
