// the user agent can't be trusted here: macos and linux both run webkit, and webkitgtk may
// claim to be a mac. the os plugin asks the backend instead
import { platform } from "@tauri-apps/plugin-os";

const current = platform();

export const isMacOS = current === "macos";
export const isWindows = current === "windows";
export const isLinux = current === "linux";
