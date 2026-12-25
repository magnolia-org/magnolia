import type { Attachment } from "svelte/attachments";

const FADE_MS = 250;

/** keeps an image hidden until it has loaded, so it never draws in from the top */
export const fadeInImage: Attachment<HTMLImageElement> = (image) => {
  if (image.complete) return;

  function reveal() {
    image.style.opacity = "";
    image.animate({ opacity: ["0", getComputedStyle(image).opacity] }, { duration: FADE_MS, easing: "ease-out" });
  }

  image.style.opacity = "0";
  image.addEventListener("load", reveal, { once: true });
  return () => image.removeEventListener("load", reveal);
};
