const KEPT = "translate-language";
const SOURCE = "en";

const names = new Intl.DisplayNames([SOURCE], { type: "language" });

export function languageName(code: string): string {
  return names.of(code) ?? code;
}

export function translatedLanguages(all: readonly string[]): string[] {
  return all.filter((code) => code !== SOURCE).sort();
}

function keptLanguage(): string | null {
  try {
    return localStorage.getItem(KEPT);
  } catch {
    return null;
  }
}

export function keepLanguage(code: string) {
  try {
    localStorage.setItem(KEPT, code);
  } catch {
    return;
  }
}

export function languageToTranslate(
  all: readonly string[],
  shown: string,
): string | null {
  const offered = translatedLanguages(all);
  const kept = keptLanguage();
  if (kept !== null && offered.includes(kept)) return kept;
  if (offered.includes(shown)) return shown;
  return offered[0] ?? null;
}

export function translatingLabel(code: string): string {
  return `Translating into ${languageName(code)}`;
}
