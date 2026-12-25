import {
  currentMonitor, getCurrentWindow, LogicalPosition, LogicalSize, type PhysicalPosition, type PhysicalSize,
} from "@tauri-apps/api/window";
import { setMiniPlayerWindow } from "../api/backend";
import { isMacOS, isWindows } from "../utils/platform";

/** also set in tauri.conf.json */
const FULL_MIN_SIZE = new LogicalSize(1000, 700);
const MINI_LONG_EDGE = 480;
const MINI_MIN_LONG_EDGE = 320;
// the options need this much room to open
const MINI_MIN_SHORT_EDGE = 180;
const MINI_SCREEN_MARGIN = 24;
const RESIZE_SETTLE_MS = 150;

interface WindowPlace {
  maximized: boolean;
  size: LogicalSize;
  position: LogicalPosition;
}

/** switches the app window between its normal size, fullscreen and the mini player */
export class PlayerWindow {
  fullscreen = $state(false);
  mini = $state(false);
  pinned = $state(true);

  #window = getCurrentWindow();
  #aspect: () => number;
  #before: WindowPlace | null = null;
  #maximizedBeforeFullscreen = false;
  #stopKeepingShape: (() => void) | null = null;

  /** `aspect` is the video's width divided by its height, which the mini player keeps */
  constructor(aspect: () => number) {
    this.#aspect = aspect;
  }

  /** follows changes made outside the app, such as macos' green button. returns a function that stops */
  watch() {
    return this.#window.onResized(async () => {
      this.fullscreen = await this.#window.isFullscreen();
    });
  }

  async toggleFullscreen() {
    if (this.mini) await this.leaveMini();
    try {
      if (this.fullscreen) await this.#leaveFullscreen();
      else await this.#enterFullscreen();
    } catch (error) {
      console.error("failed to switch fullscreen:", error);
    }
  }

  async #enterFullscreen() {
    // webview2 draws a maximized window wrong in fullscreen, so restore it first
    this.#maximizedBeforeFullscreen = isWindows && (await this.#window.isMaximized());
    if (this.#maximizedBeforeFullscreen) await this.#window.unmaximize();
    await this.#window.setFullscreen(true);
    this.fullscreen = true;
  }

  async #leaveFullscreen({ restore = true } = {}) {
    await this.#window.setFullscreen(false);
    this.fullscreen = false;
    if (restore && this.#maximizedBeforeFullscreen) await this.#window.maximize();
    this.#maximizedBeforeFullscreen = false;
  }

  toggleMini() {
    return this.mini ? this.leaveMini() : this.#enterMini();
  }

  async togglePinned() {
    this.pinned = !this.pinned;
    if (this.mini) await this.#window.setAlwaysOnTop(this.pinned).catch(logFailure);
  }

  async #enterMini() {
    try {
      if (this.fullscreen) await this.#leaveFullscreen({ restore: false });
      this.#before = await this.#currentPlace();
      if (this.#before.maximized) await this.#window.unmaximize();

      const smallest = this.#smallestMiniSize();
      const size = this.#miniSize(MINI_LONG_EDGE);
      const start = size.width < smallest.width ? smallest : size;
      // the normal minimum is larger than the mini player
      await this.#window.setMinSize(smallest);
      await this.#window.setSize(start);
      await this.#moveToCorner(start);
      await this.#keepShape();
      await this.#window.setAlwaysOnTop(this.pinned);
      this.mini = true;
    } catch (error) {
      console.error("failed to open the mini player:", error);
    }
  }

  async leaveMini() {
    if (!this.mini) return;
    try {
      // the window can't take its old shape while the mini player's is locked
      this.#stopKeepingShape?.();
      this.#stopKeepingShape = null;
      await setMiniPlayerWindow(false, null).catch(logFailure);
      await this.#window.setAlwaysOnTop(false);
      await this.#window.setMinSize(FULL_MIN_SIZE);
      if (this.#before) await this.#returnTo(this.#before);
    } catch (error) {
      console.error("failed to leave the mini player:", error);
    } finally {
      this.#before = null;
      this.mini = false;
    }
  }

  /** a new file can have another shape: keep the width, fix the height */
  async refit() {
    if (!this.mini) return;
    try {
      const smallest = this.#smallestMiniSize();
      const width = Math.max((await this.#logicalSize()).width, smallest.width);
      await this.#window.setMinSize(smallest);
      await this.#window.setSize(new LogicalSize(width, Math.round(width / this.#aspect())));
      await setMiniPlayerWindow(true, this.#aspect());
    } catch (error) {
      console.error("failed to refit the mini player:", error);
    }
  }

  async #currentPlace(): Promise<WindowPlace> {
    const scale = await this.#window.scaleFactor();
    const [maximized, size, position]: [boolean, PhysicalSize, PhysicalPosition] = await Promise.all([
      this.#window.isMaximized(),
      this.#window.innerSize(),
      this.#window.outerPosition(),
    ]);
    return { maximized, size: size.toLogical(scale), position: position.toLogical(scale) };
  }

  async #returnTo({ maximized, size, position }: WindowPlace) {
    await this.#window.setSize(
      new LogicalSize(Math.max(size.width, FULL_MIN_SIZE.width), Math.max(size.height, FULL_MIN_SIZE.height)),
    );
    await this.#window.setPosition(position);
    if (maximized) await this.#window.maximize();
  }

  /** macos and windows lock the shape while the window is dragged. on linux, and after windows snaps it,
   *  it is put right once a resize settles */
  async #keepShape() {
    await setMiniPlayerWindow(true, this.#aspect()).catch(logFailure);
    if (isMacOS) return;
    let settle: ReturnType<typeof setTimeout>;
    const unlisten = await this.#window.onResized(() => {
      clearTimeout(settle);
      settle = setTimeout(async () => {
        const { width, height } = await this.#logicalSize();
        const fitting = Math.round(width / this.#aspect());
        if (this.mini && Math.abs(fitting - height) > 1) await this.#window.setSize(new LogicalSize(width, fitting));
      }, RESIZE_SETTLE_MS);
    });
    this.#stopKeepingShape = () => {
      clearTimeout(settle);
      unlisten();
    };
  }

  async #moveToCorner({ width, height }: LogicalSize) {
    const monitor = await currentMonitor();
    if (!monitor) return;
    const area = monitor.workArea ?? monitor;
    const origin = area.position.toLogical(monitor.scaleFactor);
    const bounds = area.size.toLogical(monitor.scaleFactor);
    await this.#window.setPosition(
      new LogicalPosition(
        Math.round(origin.x + bounds.width - width - MINI_SCREEN_MARGIN),
        Math.round(origin.y + bounds.height - height - MINI_SCREEN_MARGIN),
      ),
    );
  }

  async #logicalSize(): Promise<LogicalSize> {
    const [size, scale] = await Promise.all([this.#window.innerSize(), this.#window.scaleFactor()]);
    return size.toLogical(scale);
  }

  #miniSize(longEdge: number): LogicalSize {
    const aspect = this.#aspect();
    return aspect >= 1
      ? new LogicalSize(longEdge, Math.round(longEdge / aspect))
      : new LogicalSize(Math.round(longEdge * aspect), longEdge);
  }

  #smallestMiniSize(): LogicalSize {
    const { width, height } = this.#miniSize(MINI_MIN_LONG_EDGE);
    const grow = Math.max(1, MINI_MIN_SHORT_EDGE / Math.min(width, height));
    return new LogicalSize(Math.round(width * grow), Math.round(height * grow));
  }
}

function logFailure(error: unknown) {
  console.error("failed to change the window:", error);
}
