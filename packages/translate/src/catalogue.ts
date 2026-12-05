import { formatter } from "@lingui/format-po";

export interface Entry {
  id: string;
  english: string;
  notes: string[];
  files: string[];
  translation: string;
}

export type Catalogue = ReadonlyMap<string, Entry>;

const SOURCE = "en";
const format = formatter({ lineNumbers: false });

function read(text: string, locale: string) {
  return format.parse(text, {
    locale,
    sourceLocale: SOURCE,
    filename: `${locale}.po`,
  });
}

export async function catalogueOf(
  english: string,
  translated: string,
  language: string,
): Promise<Catalogue> {
  const [source, target] = await Promise.all([
    read(english, SOURCE),
    read(translated, language),
  ]);
  const entries = new Map<string, Entry>();
  for (const [id, message] of Object.entries(source ?? {})) {
    if (message.obsolete) continue;
    entries.set(id, {
      id,
      english: message.message ?? id,
      notes: message.comments ?? [],
      files: (message.origin ?? []).map(([file]) => file),
      translation: target?.[id]?.translation ?? "",
    });
  }
  return entries;
}

const COUNTED = /^\{\w+, plural, one \{(.*)\} other \{(.*)\}\}$/;

export function isCounted(english: string): boolean {
  return /\{\w+, plural,/.test(english);
}

export function formsOf(english: string): string[] {
  const whole = COUNTED.exec(english);
  return whole ? [whole[1], whole[2]] : [english];
}

export function shortOf(english: string): string {
  const forms = formsOf(english);
  return forms[forms.length - 1];
}

export function translatedIn(catalogue: Catalogue): number {
  let translated = 0;
  for (const entry of catalogue.values()) {
    if (entry.translation !== "") translated += 1;
  }
  return translated;
}
