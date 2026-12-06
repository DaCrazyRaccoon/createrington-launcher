import { fieldOf } from "../apostrophes";
import { isCounted, type Catalogue, type Entry } from "../catalogue";
import { countedOf } from "../counted";
import { isChanged, isLeftToDo, statusOf, typedOf, type Work } from "../work";

export const FILTERS = [
  { key: "all", label: "All texts" },
  { key: "todo", label: "Untranslated" },
  { key: "changed", label: "Changed here" },
  { key: "problem", label: "With a problem" },
  { key: "counted", label: "Counted texts" },
] as const;

export type Filter = (typeof FILTERS)[number]["key"];

/** What the list of every text is narrowed to. */
export interface Listing {
  query: string;
  filter: Filter;
}

export const EVERYTHING: Listing = { query: "", filter: "all" };

/** The words of a message as a translator reads them: a counted one without the braces around its forms, an apostrophe once. */
export function wordsIn(message: string): string {
  const counted = isCounted(message) ? countedOf(message) : null;
  const words = counted
    ? [...Object.values(counted.parts), ...Object.values(counted.sentence)]
        .flatMap((forms) => Object.values(forms))
        .join(" ")
    : message;
  return fieldOf(words).shown;
}

const english = new WeakMap<Entry, string>();

function englishOf(entry: Entry): string {
  let words = english.get(entry);
  if (words === undefined) {
    words = wordsIn(entry.english).toLowerCase();
    english.set(entry, words);
  }
  return words;
}

function isFound(entry: Entry, work: Work, wanted: string): boolean {
  return (
    wanted === "" ||
    englishOf(entry).includes(wanted) ||
    wordsIn(typedOf(entry, work)).toLowerCase().includes(wanted)
  );
}

function isKept(entry: Entry, work: Work, filter: Filter): boolean {
  switch (filter) {
    case "todo":
      return isLeftToDo(entry, work);
    case "changed":
      return entry.id in work && isChanged(entry, work);
    case "problem":
      return statusOf(entry, work) === "problem";
    case "counted":
      return isCounted(entry.english);
    default:
      return true;
  }
}

/** The texts of the list in the order of the file: what the filter and the search keep, and the open one, which what is typed in it must not take out of the list. */
export function listedIn(
  catalogue: Catalogue,
  work: Work,
  { query, filter }: Listing,
  open: string | null = null,
): Entry[] {
  const wanted = query.trim().toLowerCase();
  return [...catalogue.values()].filter(
    (entry) =>
      entry.id === open ||
      (isKept(entry, work, filter) && isFound(entry, work, wanted)),
  );
}

/** The text Next opens after one: the next of the list that is not translated, going round, else the one after it. */
export function nextIn(
  ids: readonly string[],
  from: string,
  isUntranslated: (id: string) => boolean,
): string {
  const at = ids.indexOf(from);
  const after = [...ids.slice(at + 1), ...ids.slice(0, Math.max(at, 0))];
  return after.find(isUntranslated) ?? after[0] ?? from;
}
