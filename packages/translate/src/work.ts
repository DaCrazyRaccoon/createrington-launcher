import { setupI18n, type Messages } from "@lingui/core";
import { compileMessageOrThrow } from "@lingui/message-utils/compileMessage";
import { isCounted, type Catalogue, type Entry } from "./catalogue";
import { faultsOf, type Fault } from "./problems.mjs";
import { drawnTextOf, type Values } from "./probe/record";

/** What a translator typed on top of the catalogue of the build, by message id. An empty text takes a translation of the build away. */
export type Work = Readonly<Record<string, string>>;

export type Status = "none" | "done" | "yours" | "problem";

export function canBeTyped(entry: Entry): boolean {
  return !isCounted(entry.english);
}

export function typedOf(entry: Entry, work: Work): string {
  return work[entry.id] ?? entry.translation;
}

export function faultsIn(entry: Entry, work: Work): Fault[] {
  const text = typedOf(entry, work);
  return text === "" ? [] : faultsOf(entry.english, text);
}

export function isChanged(entry: Entry, work: Work): boolean {
  return typedOf(entry, work) !== entry.translation;
}

export function statusOf(entry: Entry, work: Work): Status {
  if (typedOf(entry, work) === "") return "none";
  if (!isChanged(entry, work)) return "done";
  return faultsIn(entry, work).length > 0 ? "problem" : "yours";
}

export function isLeftToDo(entry: Entry, work: Work): boolean {
  const status = statusOf(entry, work);
  return status === "none" || status === "problem";
}

export function withTyped(work: Work, entry: Entry, text: string): Work {
  const others = Object.fromEntries(
    Object.entries(work).filter(([id]) => id !== entry.id),
  );
  return text === entry.translation ? others : { ...others, [entry.id]: text };
}

function entriesIn(catalogue: Catalogue, work: Work): Entry[] {
  return Object.keys(work).flatMap((id) => catalogue.get(id) ?? []);
}

export function changedIn(catalogue: Catalogue, work: Work): Entry[] {
  return entriesIn(catalogue, work).filter((entry) => isChanged(entry, work));
}

export function translatedIn(catalogue: Catalogue, work: Work): number {
  let translated = 0;
  for (const entry of catalogue.values()) {
    if (entry.translation !== "") translated += 1;
  }
  for (const entry of changedIn(catalogue, work)) {
    const before = entry.translation !== "";
    const now = !isLeftToDo(entry, work);
    translated += Number(now) - Number(before);
  }
  return translated;
}

const BREAKS_THE_TEXT: readonly Fault["kind"][] = ["braces", "elements"];

/** The message the launcher draws for a text: what is typed, or the English while nothing is typed or what is typed cannot be drawn. */
export function shownOf(entry: Entry, work: Work): string {
  const broken = faultsIn(entry, work).some((fault) =>
    BREAKS_THE_TEXT.includes(fault.kind),
  );
  return (!broken && typedOf(entry, work)) || entry.english;
}

export function messagesOf(entries: readonly Entry[], work: Work): Messages {
  return Object.fromEntries(
    entries.map((entry) => [
      entry.id,
      compileMessageOrThrow(shownOf(entry, work)),
    ]),
  );
}

/** What a typed text makes with the values the launcher has for it right now, `null` when it makes nothing yet. */
export function madeOf(
  text: string,
  language: string,
  values: Values,
): string | null {
  try {
    const made = compileMessageOrThrow(text);
    const i18n = setupI18n({
      locale: language,
      messages: { [language]: { made } },
    });
    return drawnTextOf(i18n._("made", values));
  } catch {
    return null;
  }
}
