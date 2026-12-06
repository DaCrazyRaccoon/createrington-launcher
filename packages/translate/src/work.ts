import type { Messages } from "@lingui/core";
import { compileMessageOrThrow } from "@lingui/message-utils/compileMessage";
import type { Catalogue, Entry } from "./catalogue";
import {
  blankOf,
  countedOf,
  faultsOfCounted,
  isEmpty,
  shapeOf,
  writtenOf,
  type Counted,
  type CountedFault,
} from "./counted";
import { faultsOf } from "./problems.mjs";

/** What a translator typed for one text: its message, or the boxes of a counted text. */
export type Typed = string | Counted;

/** What a translator typed on top of the catalogue of the build, by message id. An empty text takes a translation of the build away. */
export type Work = Readonly<Record<string, Typed>>;

export type Status = "none" | "done" | "yours" | "problem";

function boxesIn(entry: Entry, work: Work): Counted | null {
  const typed = work[entry.id];
  return typed === undefined || typeof typed === "string" ? null : typed;
}

/** The boxes of a counted text: the ones typed, else what the message reads as. `null` for a text that counts nothing, and for a message the boxes cannot hold. */
export function boxesOf(entry: Entry, work: Work): Counted | null {
  const shape = shapeOf(entry.english);
  if (!shape) return null;
  const text = typedOf(entry, work);
  return (
    boxesIn(entry, work) ?? (text === "" ? blankOf(shape) : countedOf(text))
  );
}

/** The message of a text: what was typed, else what the build has. Boxes that are not whole yet make none. */
export function typedOf(entry: Entry, work: Work): string {
  const typed = work[entry.id] ?? entry.translation;
  if (typeof typed === "string") return typed;
  const shape = shapeOf(entry.english);
  return shape ? writtenOf(shape, typed) : "";
}

/** Whether a counted text is being written in boxes that are not whole yet. It makes no message then, and the saved file keeps what the build has for it. Boxes that were all emptied are not being written: they take the translation away, as an emptied text does. */
export function isHalfWritten(entry: Entry, work: Work): boolean {
  const boxes = boxesIn(entry, work);
  return boxes !== null && typedOf(entry, work) === "" && !isEmpty(boxes);
}

export function faultsIn(entry: Entry, work: Work): CountedFault[] {
  const boxes = boxesIn(entry, work);
  const shape = boxes && shapeOf(entry.english);
  if (boxes && shape) return faultsOfCounted(entry.english, shape, boxes);
  const text = typedOf(entry, work);
  return text === "" ? [] : faultsOf(entry.english, text);
}

export function isChanged(entry: Entry, work: Work): boolean {
  return typedOf(entry, work) !== entry.translation;
}

export function statusOf(entry: Entry, work: Work): Status {
  if (!(entry.id in work)) return entry.translation === "" ? "none" : "done";
  const faulty = faultsIn(entry, work).length > 0;
  if (faulty && boxesIn(entry, work)) return "problem";
  if (typedOf(entry, work) === "") return "none";
  if (!isChanged(entry, work)) return "done";
  return faulty ? "problem" : "yours";
}

export function isLeftToDo(entry: Entry, work: Work): boolean {
  const status = statusOf(entry, work);
  return status === "none" || status === "problem";
}

function isAsBuilt(entry: Entry, typed: Typed): boolean {
  if (typeof typed === "string") return typed === entry.translation;
  const shape = shapeOf(entry.english);
  if (!shape) return false;
  const written = writtenOf(shape, typed);
  if (written !== "") return written === entry.translation;
  return (
    entry.translation === "" && typed.by === shape.english.by && isEmpty(typed)
  );
}

/** The work with what was typed for a text. What says no more than the build does is not kept. */
export function withTyped(work: Work, entry: Entry, typed: Typed): Work {
  const others = Object.fromEntries(
    Object.entries(work).filter(([id]) => id !== entry.id),
  );
  return isAsBuilt(entry, typed) ? others : { ...others, [entry.id]: typed };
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

const BREAKS_THE_TEXT: readonly CountedFault["kind"][] = ["braces", "elements"];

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
