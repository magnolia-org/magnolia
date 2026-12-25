import type { Attachment } from "svelte/attachments";

const SCROLL_IDLE_MS = 150;

// marks the node while it scrolls, so css can switch off hover effects that would cost frames
export const scrollHoverGuard: Attachment<HTMLElement> = (node) => {
  let idleTimer: ReturnType<typeof setTimeout> | undefined;

  function handleScroll() {
    node.classList.add("is-scrolling");
    clearTimeout(idleTimer);
    idleTimer = setTimeout(() => node.classList.remove("is-scrolling"), SCROLL_IDLE_MS);
  }

  node.addEventListener("scroll", handleScroll, { passive: true });

  return () => {
    node.removeEventListener("scroll", handleScroll);
    clearTimeout(idleTimer);
  };
};
