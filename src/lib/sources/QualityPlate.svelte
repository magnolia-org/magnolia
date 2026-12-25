<script lang="ts">
  import type { Resolution } from "../types/search";
  import { hdrLabel } from "./sourceLabels";
  import "../../styles/sources/quality-plate.css";

  interface Props {
    resolution: Resolution | null | undefined;
    hdr?: string[];
    size?: "small" | "medium" | "large";
  }

  let { resolution, hdr, size = "medium" }: Props = $props();

  const TIERS: Partial<Record<Resolution, string>> = { "8K": "gold", "4K": "gold", "1440p": "silver", "1080p": "silver" };
</script>

<div class={["quality-plate", size, TIERS[resolution ?? "SD"]]}>
  <strong>{resolution ?? "?"}</strong>
  {#if hdrLabel(hdr) && size !== "small"}<small>{hdrLabel(hdr)}</small>{/if}
</div>
