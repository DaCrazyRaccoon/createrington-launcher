import { t } from "@lingui/core/macro";
import progress from "../locales/progress.json";
import { percentLabel } from "./format";
import { SOURCE_LANGUAGE, type Language } from "./language";

export const TRANSLATIONS_PAGE =
  "https://github.com/matejhozlar/createrington-launcher";
export const TRANSLATING_GUIDE = `${TRANSLATIONS_PAGE}/blob/dev/CONTRIBUTING.md#translating`;
export const TRANSLATIONS_FOLDER = "src/locales";
const COMPLETE = 100;
const shares: Partial<Record<Language, number>> = progress;

export function languageName(language: Language): string {
  const name =
    new Intl.DisplayNames([language], { type: "language" }).of(language) ??
    language;
  return `${name.charAt(0).toLocaleUpperCase(language)}${name.slice(1)}`;
}

export function translatedShare(language: Language): number {
  return language === SOURCE_LANGUAGE ? COMPLETE : (shares[language] ?? 0);
}

export function languageLabel(language: Language): string {
  const name = languageName(language);
  const translated = translatedShare(language);
  if (translated >= COMPLETE) return name;
  const share = percentLabel(translated / COMPLETE);
  return t({
    message: `${name} (${share})`,
    comment: "A language and how much of the launcher is translated into it",
  });
}
