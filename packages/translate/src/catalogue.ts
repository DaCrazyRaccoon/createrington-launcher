import { formatter } from "@lingui/format-po";

export interface Entry {
  id: string;
  english: string;
  notes: string[];
  files: string[];
  translation: string;
}

export type Catalogue = ReadonlyMap<string, Entry>;

export interface Source {
  language: string;
  catalogue: Catalogue;
  /** The text of the language's `.po` file as the build has it. */
  file: string;
}

const ENGLISH = "en";
const format = formatter({ lineNumbers: false });

const placed = (locale: string) => ({
  locale,
  sourceLocale: ENGLISH,
  filename: `${locale}.po`,
});

export async function readPo(text: string, locale: string) {
  return format.parse(text, placed(locale));
}

export async function writtenPo(
  catalogue: Awaited<ReturnType<typeof readPo>>,
  { file, language }: Source,
): Promise<string> {
  return format.serialize(catalogue, { ...placed(language), existing: file });
}

export async function sourceOf(
  english: string,
  translated: string,
  language: string,
): Promise<Source> {
  const [source, target] = await Promise.all([
    readPo(english, ENGLISH),
    readPo(translated, language),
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
  return { language, catalogue: entries, file: translated };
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
