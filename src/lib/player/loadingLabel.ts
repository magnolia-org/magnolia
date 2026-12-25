import type { PlaybackLoading } from "../types/player";
import { formatSpeed, plural } from "../utils/format";

/** what the play button says while it loads */
export function loadingLabel(loading: PlaybackLoading): { label: string; detail: string } {
  const peers = plural(loading.peers, "peer");
  const transfer = loading.speed > 0 ? `${peers}, ${formatSpeed(loading.speed)}` : loading.peers > 0 ? peers : "Almost there";
  switch (loading.stage) {
    case "buffering":
      return { label: "Buffering", detail: transfer };
    case "starting":
      return { label: "Starting", detail: transfer };
    default:
      return {
        label: loading.service ? `Asking ${loading.service}` : "Finding peers",
        detail: "This takes a moment",
      };
  }
}
