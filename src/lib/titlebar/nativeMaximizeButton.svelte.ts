import { listen } from "@tauri-apps/api/event";
import type { Attachment } from "svelte/attachments";
import { placeMaximizeButton } from "../api/backend";

// the rest of the button's height stays with the page, so the window can still be resized by its top edge
const EDGE = 6;

type MouseAction = "enter" | "leave" | "press" | "click";

/**
 * has windows 11 show its snap layouts above the maximize button. it only does that for a native one,
 * so the backend lays an invisible one on top, which takes the mouse and tells what it does
 */
export class NativeMaximizeButton {
  hovered = $state(false);
  pressed = $state(false);

  #onclick: () => void;

  constructor(onclick: () => void) {
    this.#onclick = onclick;
  }

  /** keeps the native button on top of this one, as long as it is attached */
  cover: Attachment<HTMLElement> = (button) => {
    const place = () => this.#placeOver(button);
    place();
    window.addEventListener("resize", place);
    const listening = listen<MouseAction>("maximize-button-mouse", ({ payload }) => this.#handleMouse(payload));

    return () => {
      window.removeEventListener("resize", place);
      listening.then((stop) => stop());
      this.#handleMouse("leave");
      placeMaximizeButton(null).catch(reportFailure);
    };
  };

  #placeOver(button: HTMLElement) {
    const { left, width } = button.getBoundingClientRect();
    const toPhysical = (length: number) => Math.round(length * devicePixelRatio);
    placeMaximizeButton({
      x: toPhysical(left),
      // the bar slides in and out, but it always ends up at the top
      y: toPhysical(EDGE),
      width: toPhysical(width),
      height: toPhysical(button.offsetHeight - 2 * EDGE),
    }).catch(reportFailure);
  }

  #handleMouse(action: MouseAction) {
    this.hovered = action !== "leave";
    this.pressed = action === "press";
    if (action === "click") this.#onclick();
  }
}

function reportFailure(error: unknown) {
  console.error("failed to place the native maximize button:", error);
}
