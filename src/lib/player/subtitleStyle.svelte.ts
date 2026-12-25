import { setMpvOption } from "./mpv";

export interface SubtitleStyle {
  /** "default" is the system's sans serif */
  font: "Geist" | "default";
  fontSize: number;
  bold: boolean;
  color: string;
  outlineSize: number;
  outlineColor: string;
  backgroundColor: string;
  /** from 0 to 1 */
  backgroundOpacity: number;
  /** distance from the bottom edge */
  windowMargin: number;
  /** also restyles subtitles that bring their own look */
  overrideAssStyles: boolean;
}

const STORAGE_KEY = "subtitleSettings";

const DEFAULTS: SubtitleStyle = {
  font: "Geist",
  fontSize: 34,
  bold: false,
  color: "#ffffff",
  outlineSize: 2,
  outlineColor: "#000000",
  backgroundColor: "#000000",
  backgroundOpacity: 0,
  windowMargin: 60,
  overrideAssStyles: false,
};

/** how subtitles look in every video, kept in local storage */
class SubtitleStyleStore {
  current = $state.raw(readSaved());

  change(changes: Partial<SubtitleStyle>) {
    this.current = { ...this.current, ...changes };
    localStorage.setItem(STORAGE_KEY, JSON.stringify(this.current));
    this.apply();
  }

  reset() {
    this.change(DEFAULTS);
  }

  apply() {
    for (const [name, value] of Object.entries(mpvOptions(this.current))) setMpvOption(name, value);
  }
}

function readSaved(): SubtitleStyle {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    // before the background had a color its opacity never showed, so don't let a box appear now
    if (!("backgroundColor" in saved)) delete saved.backgroundOpacity;
    return { ...DEFAULTS, ...saved };
  } catch (error) {
    console.error("failed to read the saved subtitle style:", error);
    return DEFAULTS;
  }
}

/** mpv writes colors as #AARRGGBB */
function mpvColor(hex: string, opacity = 1): string {
  const alpha = Math.round(opacity * 255).toString(16).padStart(2, "0");
  return `#${alpha}${hex.slice(1)}`.toUpperCase();
}

function mpvOptions(style: SubtitleStyle): Record<string, string | number> {
  const outlineColor = mpvColor(style.outlineColor);
  return {
    "sub-font": style.font === "default" ? "sans-serif" : style.font,
    "sub-font-size": style.fontSize,
    "sub-bold": style.bold ? "yes" : "no",
    "sub-color": mpvColor(style.color),
    // mpv before 0.36 only knows the border names, later versions take both
    "sub-outline-size": style.outlineSize,
    "sub-border-size": style.outlineSize,
    "sub-outline-color": outlineColor,
    "sub-border-color": outlineColor,
    "sub-shadow-offset": 0,
    // the other border styles ignore the background color
    "sub-border-style": style.backgroundOpacity > 0 ? "background-box" : "outline-and-shadow",
    "sub-back-color": mpvColor(style.backgroundColor, style.backgroundOpacity),
    "sub-margin-y": style.windowMargin,
    "sub-ass-override": style.overrideAssStyles ? "force" : "yes",
  };
}

export const subtitleStyle = new SubtitleStyleStore();
