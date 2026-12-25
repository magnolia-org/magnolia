import { invoke } from "@tauri-apps/api/core";
import { setMpvOption } from "./mpv";

export type ScalingLevel = "fast" | "balanced" | "quality";

/** what scales the picture. null where mpv decides on its own, which is everywhere but linux */
export type ScalingMode = "gpu" | "sw";

interface Scaler {
  /** the name shown next to the setting */
  hint: string;
  options: Record<string, string>;
}

const SCALERS: Record<ScalingMode, Record<ScalingLevel, Scaler>> = {
  gpu: {
    fast: { hint: "Bilinear", options: { scale: "bilinear", dscale: "bilinear", cscale: "bilinear" } },
    balanced: { hint: "Spline36", options: { scale: "spline36", dscale: "mitchell", cscale: "spline36" } },
    quality: {
      hint: "EWA Lanczos",
      options: { scale: "ewa_lanczossharp", dscale: "mitchell", cscale: "ewa_lanczossharp" },
    },
  },
  sw: {
    fast: { hint: "Bilinear", options: { "zimg-scaler": "bilinear", "sws-scaler": "fast-bilinear" } },
    balanced: { hint: "Bicubic", options: { "zimg-scaler": "bicubic", "sws-scaler": "bicubic" } },
    quality: { hint: "Lanczos", options: { "zimg-scaler": "lanczos", "sws-scaler": "lanczos" } },
  },
};

export const SCALING_LEVELS: { id: ScalingLevel; label: string }[] = [
  { id: "fast", label: "Fast" },
  { id: "balanced", label: "Balanced" },
  { id: "quality", label: "Quality" },
];

export function getScalingMode() {
  return invoke<ScalingMode | null>("get_scaling_mode").catch(() => null);
}

export function toScalingLevel(saved: string): ScalingLevel {
  return SCALING_LEVELS.find(({ id }) => id === saved)?.id ?? "balanced";
}

export function scalingHint(mode: ScalingMode, level: ScalingLevel): string {
  return SCALERS[mode][level].hint;
}

export function applyScaling(mode: ScalingMode, level: ScalingLevel) {
  for (const [name, value] of Object.entries(SCALERS[mode][level].options)) setMpvOption(name, value);
}
