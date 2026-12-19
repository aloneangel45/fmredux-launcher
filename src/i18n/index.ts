import type { LanguageCode } from "../types";
import type { Translation } from "./tr";
import { tr } from "./tr";
import { en } from "./en";
import { ar } from "./ar";
import { pt } from "./pt";
import { es } from "./es";
import { fr } from "./fr";
import { de } from "./de";
import { id } from "./id";
import { it } from "./it";
import { pl } from "./pl";
import { ja } from "./ja";

export interface LanguageMeta {
  code: LanguageCode;
  nativeName: string;
  englishName: string;
  shortCode: string;
  rtl?: boolean;
}

export const SUPPORTED_LANGUAGES: readonly LanguageMeta[] = [
  { code: "tr", nativeName: "Türkçe", englishName: "Turkish", shortCode: "TR" },
  { code: "en", nativeName: "English", englishName: "English", shortCode: "EN" },
  { code: "ar", nativeName: "العربية", englishName: "Arabic", shortCode: "AR", rtl: true },
  { code: "pt", nativeName: "Português", englishName: "Portuguese", shortCode: "PT" },
  { code: "es", nativeName: "Español", englishName: "Spanish", shortCode: "ES" },
  { code: "fr", nativeName: "Français", englishName: "French", shortCode: "FR" },
  { code: "de", nativeName: "Deutsch", englishName: "German", shortCode: "DE" },
  { code: "id", nativeName: "Bahasa Indonesia", englishName: "Indonesian", shortCode: "ID" },
  { code: "it", nativeName: "Italiano", englishName: "Italian", shortCode: "IT" },
  { code: "pl", nativeName: "Polski", englishName: "Polish", shortCode: "PL" },
  { code: "ja", nativeName: "日本語", englishName: "Japanese", shortCode: "JA" },
] as const;

export const TRANSLATIONS: Record<LanguageCode, Translation> = {
  tr,
  en,
  ar,
  pt,
  es,
  fr,
  de,
  id,
  it,
  pl,
  ja,
};

export function normalizeLanguage(raw?: string | null): LanguageCode {
  const code = (raw ?? "tr").trim().toLowerCase();
  if (code in TRANSLATIONS) {
    return code as LanguageCode;
  }
  return "tr";
}

export function isRtlLanguage(lang: LanguageCode): boolean {
  return lang === "ar";
}

export function getTranslation(lang: LanguageCode): Translation {
  return TRANSLATIONS[lang] ?? en;
}

export function getLanguageMeta(lang: LanguageCode): LanguageMeta {
  return SUPPORTED_LANGUAGES.find((l) => l.code === lang) ?? SUPPORTED_LANGUAGES[0];
}
