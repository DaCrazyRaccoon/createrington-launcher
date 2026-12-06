import { readPo, type Catalogue, type Entry, type Source } from "./catalogue";
import { languageName } from "./languages";
import { faultsOf } from "./problems.mjs";
import { typedOf, withTyped, type Work } from "./work";

export interface PickedFile {
  name: string;
  text: string;
}

/** What a picked `.po` file holds for the texts of the build. */
export interface FileRead {
  name: string;
  /** Its translations of texts the build has, by message id. */
  texts: Readonly<Record<string, string>>;
  /** How many translations the file holds. */
  held: number;
  /** How many of them belong to a text the build does not have. */
  unknown: number;
}

/** A picked file that is not taken, and why. */
export interface Refused {
  name: string;
  reason: string;
}

/** What taking a file in does to the work in hand. */
export interface Taking {
  work: Work;
  /** The texts that read differently once the file is taken in. */
  changed: Entry[];
  /** How many translations nobody typed here. */
  fresh: number;
  /** How many take the place of what was typed here. */
  replaced: number;
  /** How many come in with a problem. */
  faulty: number;
}

const LANGUAGE =
  /^"Language:[ \t]*([A-Za-z]{2,3})(?:[-_][A-Za-z0-9]+)*[ \t]*\\n"/m;

/** The language a `.po` file says it is written in, without its region. */
export function languageOf(text: string): string | null {
  const [head] = text
    .replace(/\r\n/g, "\n")
    .trimStart()
    .split(/\n[ \t]*\n/);
  const named = LANGUAGE.exec(head);
  return named ? named[1].toLowerCase() : null;
}

function reasonOf(other: string, languages: readonly string[]): string {
  const name = languageName(other);
  return languages.includes(other)
    ? `This file is ${name}. Switch to ${name} to open it.`
    : `This file is ${name}. This build has no ${name} to translate.`;
}

export function isRefused(read: FileRead | Refused): read is Refused {
  return "reason" in read;
}

/** A picked file read for the language being translated. A file of another language is refused, one that names no language is taken as this one. */
export async function fileRead(
  { name, text }: PickedFile,
  { language, catalogue }: Source,
  languages: readonly string[],
): Promise<FileRead | Refused> {
  const written = languageOf(text);
  if (written !== null && written !== language) {
    return { name, reason: reasonOf(written, languages) };
  }
  const file = await readPo(text, language).catch(() => null);
  const texts: Record<string, string> = {};
  let held = 0;
  let unknown = 0;
  for (const [id, message] of Object.entries(file ?? {})) {
    if (message.obsolete || !message.translation) continue;
    held += 1;
    if (catalogue.has(id)) texts[id] = message.translation;
    else unknown += 1;
  }
  if (held === 0) return { name, reason: "It holds no translation." };
  return { name, texts, held, unknown };
}

/** The work with a file taken in: a text the file has differently from the build is taken, over what was typed here. A text the file leaves empty changes nothing. */
export function takingOf(
  catalogue: Catalogue,
  work: Work,
  { texts }: FileRead,
): Taking {
  const taking: Taking = {
    work,
    changed: [],
    fresh: 0,
    replaced: 0,
    faulty: 0,
  };
  for (const [id, text] of Object.entries(texts)) {
    const entry = catalogue.get(id);
    if (!entry || text === entry.translation) continue;
    if (id in work && typedOf(entry, work) === text) continue;
    if (id in work) taking.replaced += 1;
    else taking.fresh += 1;
    if (faultsOf(entry.english, text).length > 0) taking.faulty += 1;
    taking.work = withTyped(taking.work, entry, text);
    taking.changed.push(entry);
  }
  return taking;
}
