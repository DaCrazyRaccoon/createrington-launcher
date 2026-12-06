import { formatter } from "@lingui/format-po";

export interface Entry {
  id: string;
  english: string;
  /** What the source names a text by when another one reads the same in English. */
  context: string | null;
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
      context: message.context ?? null,
      notes: message.comments ?? [],
      files: (message.origin ?? []).map(([file]) => file),
      translation: target?.[id]?.translation ?? "",
    });
  }
  return { language, catalogue: entries, file: translated };
}

/** The texts that read the same in English as another one, each with the others. */
export function alikeIn(
  catalogue: Catalogue,
): ReadonlyMap<string, readonly Entry[]> {
  const reading = new Map<string, Entry[]>();
  for (const entry of catalogue.values()) {
    const same = reading.get(entry.english);
    if (same) same.push(entry);
    else reading.set(entry.english, [entry]);
  }
  const alike = new Map<string, Entry[]>();
  for (const same of reading.values()) {
    if (same.length < 2) continue;
    for (const entry of same) {
      alike.set(
        entry.id,
        same.filter((other) => other !== entry),
      );
    }
  }
  return alike;
}

export function isCounted(english: string): boolean {
  return /\{\w+, plural,/.test(english);
}
