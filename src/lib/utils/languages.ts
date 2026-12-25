import { flagImage } from "./flags";

/** languages subtitles can be picked in automatically */
const SUBTITLE_LANGUAGES = [
  "en", "es", "fr", "de", "it", "pt", "ru", "nl", "pl", "sv", "tr", "ar", "ja", "ko", "zh",
] as const;

/** flags for languages whose most likely country is not the one people expect */
const FLAG_COUNTRIES: Record<string, string> = { en: "GB", pt: "PT", ar: "SA" };

/** spellings used by subtitle sites that are no language code */
const UNUSUAL_CODES: Record<string, string> = {
  "br-pt": "pt-BR",
  "pt-pt": "pt",
  pob: "pt-BR",
  "big-5-code": "zh-Hant",
  "chinese-bg-code": "zh",
  "farsi-persian": "fa",
  scc: "sr",
};

export interface Language {
  /** a code such as "en" or "pt-BR", the same for every spelling */
  code: string;
  name: string;
  flag: string | undefined;
}

const names = new Intl.DisplayNames("en", { type: "language", fallback: "none" });
const codesByName = new Map<string, string>();

/** understands "en", "eng", "pt-BR" and "English". null when it is no known language */
export function findLanguage(text: string | null | undefined): Language | null {
  const spelling = text?.trim().toLowerCase().replaceAll(/[_\s]+/g, "-");
  if (!spelling || spelling === "und") return null;
  return fromCode(UNUSUAL_CODES[spelling] ?? spelling) ?? fromCode(codeOfName(spelling));
}

function fromCode(code: string | undefined): Language | null {
  if (!code) return null;
  try {
    const locale = new Intl.Locale(Intl.getCanonicalLocales(code)[0]!);
    const name = names.of(locale.toString());
    if (!name) return null;
    const country = locale.region ?? FLAG_COUNTRIES[locale.language] ?? locale.maximize().region;
    return { code: locale.toString(), name, flag: country && flagImage(country) };
  } catch {
    // not shaped like a language code
    return null;
  }
}

function codeOfName(name: string): string | undefined {
  if (codesByName.size === 0) {
    const letters = [..."abcdefghijklmnopqrstuvwxyz"];
    for (const code of letters.flatMap((first) => letters.map((second) => first + second))) {
      const known = names.of(code)?.toLowerCase().replaceAll(" ", "-");
      if (known && !codesByName.has(known)) codesByName.set(known, code);
    }
  }
  return codesByName.get(name);
}

export const SUBTITLE_LANGUAGE_OPTIONS = [
  { id: "", label: "Off" },
  ...SUBTITLE_LANGUAGES.map((id) => {
    const { name, flag } = findLanguage(id)!;
    return { id, label: name, image: flag };
  }),
];
