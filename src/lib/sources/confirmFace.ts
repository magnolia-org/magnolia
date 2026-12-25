/** what the button that confirms a pick looks like */
export function confirmFace(downloading: boolean): { icon: string; label: string } {
  return downloading ? { icon: "ri-download-2-line", label: "Download" } : { icon: "ri-play-fill", label: "Play" };
}
