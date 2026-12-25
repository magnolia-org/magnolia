import type { Attachment } from "svelte/attachments";

const BOTTOM_MARGIN = 56;
const NAME_GAP = 14;
// the art also moves right by this share of the window, see title-hero.css
const ART_SHIFT = 0.115;
const ART_OVERSCAN = 1.04;

/**
 * keeps the distances the hero travels while loading up to date as css variables. the
 * layout offsets used here ignore transforms, so measuring also works mid-move
 */
export const trackLoadingPose: Attachment<HTMLElement> = (page) => {
  const find = (selector: string) => page.querySelector<HTMLElement>(selector)!;

  function measure() {
    const [art, hero, info, name, status] = [
      ".title-art", ".title-hero", ".title-info", ".title-name", ".title-status",
    ].map(find) as [HTMLElement, HTMLElement, HTMLElement, HTMLElement, HTMLElement];

    const { clientWidth, clientHeight } = page;
    const heroDrop = clientHeight - BOTTOM_MARGIN - (hero.offsetTop + hero.offsetHeight);
    const nameDrop = status.offsetTop - NAME_GAP - (name.offsetTop + name.offsetHeight);
    const artScale = Math.max(
      (clientWidth * (1 + ART_SHIFT)) / art.offsetWidth,
      (clientHeight * ART_OVERSCAN) / art.offsetHeight,
    );
    page.style.setProperty("--hero-drop", `${heroDrop}px`);
    page.style.setProperty("--name-drop", `${nameDrop}px`);
    page.style.setProperty("--art-scale", String(artScale));
  }

  const observer = new ResizeObserver(measure);
  observer.observe(page);
  for (const selector of [".title-info", ".title-name", ".title-status"]) observer.observe(find(selector));
  return () => observer.disconnect();
};
