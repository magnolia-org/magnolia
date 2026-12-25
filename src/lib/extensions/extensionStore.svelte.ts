import {
  installExtensionFromPath,
  installExtensionFromUrl,
  listExtensions,
  removeExtension,
  setExtensionEnabled,
  setExtensionFields,
} from "../api/backend";
import type { Extension, ExtensionType } from "../types/backend";

const URL_ORIGIN = "url:";

class ExtensionStore {
  installed = $state.raw<Extension[]>([]);
  loaded = $state(false);

  ofType(type: ExtensionType) {
    return this.installed.filter(({ manifest }) => manifest.type === type);
  }

  async load() {
    try {
      this.installed = await listExtensions();
    } catch (error) {
      console.error("failed to load the extensions:", error);
    }
    this.loaded = true;
  }

  async installFromUrl(url: string) {
    await installExtensionFromUrl(url);
    await this.load();
  }

  async installFromPath(path: string) {
    await installExtensionFromPath(path);
    await this.load();
  }

  async remove(id: string) {
    await removeExtension(id);
    await this.load();
  }

  async setEnabled(id: string, enabled: boolean) {
    await setExtensionEnabled(id, enabled);
    await this.load();
  }

  async saveFields(id: string, values: Record<string, string>) {
    await setExtensionFields(id, values);
    await this.load();
  }
}

export const extensions = new ExtensionStore();

/** the address it can be updated from, or null when it came from elsewhere */
export function sourceUrl({ origin }: Extension): string | null {
  return origin.startsWith(URL_ORIGIN) ? origin.slice(URL_ORIGIN.length) : null;
}

/** where it was installed from, short enough for a row. null when magnolia brought it along */
export function originName(extension: Extension): string | null {
  const url = sourceUrl(extension);
  if (url) return URL.canParse(url) ? new URL(url).host : url;
  if (extension.origin.startsWith("file:")) return extension.origin.split(/[\\/]/).at(-1) ?? null;
  return null;
}

/** the saved values, with the extension's defaults for the rest */
export function fieldValues({ manifest, field_values }: Extension): Record<string, string> {
  return Object.fromEntries(
    manifest.fields.map(({ key, default: preset }) => [key, field_values[key] ?? (preset == null ? "" : String(preset))]),
  );
}

/** a secret that still has to be entered, since nothing works without it */
export function missingField(extension: Extension) {
  const values = fieldValues(extension);
  return extension.manifest.fields.find(({ key, hidden }) => hidden && !values[key]);
}
