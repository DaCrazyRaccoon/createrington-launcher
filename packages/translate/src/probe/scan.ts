import { drawnTextOf, textOf, type Formatted, type Records } from "./record";

export type TextKind = "text" | "spoken";

export interface Place {
  key: string;
  label: string;
  closed: boolean;
  passing: boolean;
}

export interface Region {
  selector: string;
  label: string;
}

export interface Seen extends Formatted {
  kind: TextKind;
  /** Whether the text is an attribute of the element (a label, a placeholder) and not text inside it. */
  label: boolean;
  element: Element;
  place: Place;
}

const ATTRIBUTES: readonly (readonly [string, TextKind])[] = [
  ["placeholder", "text"],
  ["aria-label", "spoken"],
  ["aria-description", "spoken"],
  ["aria-valuetext", "spoken"],
  ["alt", "spoken"],
  ["title", "spoken"],
];
export const WATCHED_ATTRIBUTES = [
  ...ATTRIBUTES.map(([name]) => name),
  "hidden",
  "aria-hidden",
  "data-state",
];

const WITH_ATTRIBUTE = ATTRIBUTES.map(([name]) => `[${name}]`).join(",");
const DIALOG = '[role="dialog"], [role="alertdialog"]';
const MENU = '[role="menu"], [role="listbox"]';
const TOAST = "[data-sonner-toast]";
const TOOLTIP = '[role="tooltip"], [data-slot="tooltip-content"]';
const SET_ASIDE = '[aria-hidden="true"], [inert]';
const ONLY_HEARD = ".sr-only";
const FARTHEST_PARENT = 4;
const LONGEST_SENTENCE = 600;

const TOAST_PLACE: Place = place("toast", "Toast", { passing: true });
const TOOLTIP_PLACE: Place = place("tooltip", "Tooltip", { passing: true });
const MENU_PLACE: Place = place("menu", "Menu");
const PAGE_PLACE: Place = place("page", "Page");
const BEHIND_PLACE: Place = place("behind", "Behind the dialog", {
  closed: true,
});

function place(
  key: string,
  label: string,
  { closed = false, passing = false } = {},
): Place {
  return { key, label, closed, passing };
}

function nameOf(dialog: Element): string {
  const named = dialog.getAttribute("aria-labelledby");
  const title = named ? dialog.ownerDocument.getElementById(named) : null;
  return textOf(title?.textContent ?? dialog.getAttribute("aria-label") ?? "");
}

function placeOf(
  element: Element,
  regions: readonly Region[],
  dialogOpen: boolean,
): Place {
  if (element.closest(TOAST)) return TOAST_PLACE;
  if (element.closest(TOOLTIP)) return TOOLTIP_PLACE;
  if (element.closest(MENU)) return MENU_PLACE;
  const dialog = element.closest(DIALOG);
  if (dialog) {
    const name = nameOf(dialog);
    return name
      ? place(`dialog:${name}`, `Dialog: ${name}`)
      : place("dialog", "Popup");
  }
  if (dialogOpen && element.closest(SET_ASIDE)) return BEHIND_PLACE;
  const region = regions.find(({ selector }) => element.closest(selector));
  if (region) {
    return place(`region:${region.label}`, region.label, { closed: true });
  }
  return PAGE_PLACE;
}

// An element with display: contents has no box: it is not "visible" to the
// browser and shows no outline, though its text is drawn. The shared Button
// wraps its label in one.
function boxOf(element: Element): Element {
  let boxed = element;
  while (
    boxed.parentElement &&
    getComputedStyle(boxed).display === "contents"
  ) {
    boxed = boxed.parentElement;
  }
  return boxed;
}

function isDrawn(element: Element): boolean {
  if (typeof element.checkVisibility === "function") {
    return element.checkVisibility({ visibilityProperty: true });
  }
  return element.closest("[hidden]") === null;
}

function isInside(node: Node, whole: ReadonlySet<Element>): boolean {
  let parent = node.parentElement;
  for (let step = 0; parent && step < FARTHEST_PARENT; step += 1) {
    if (whole.has(parent)) return true;
    parent = parent.parentElement;
  }
  return false;
}

function sentenceAround(
  node: Node,
  records: Records,
  body: Element,
): { element: Element; made: readonly Formatted[] } | null {
  let parent = node.parentElement;
  for (let step = 0; parent && step < FARTHEST_PARENT; step += 1) {
    if (parent === body) return null;
    const all = parent.textContent ?? "";
    if (all.length > LONGEST_SENTENCE) return null;
    const made = records.shownInPiecesAs(textOf(all));
    if (made.length > 0) return { element: parent, made };
    parent = parent.parentElement;
  }
  return null;
}

export function isInPieces({ output }: Formatted): boolean {
  return drawnTextOf(output) !== textOf(output);
}

/** Writes a text the page did not draw again where it stands: one held in a state, like a toast's. */
export function drawAgain({ element, label, output }: Seen, now: string) {
  const before = textOf(output);
  if (label) {
    for (const [name] of ATTRIBUTES) {
      if (textOf(element.getAttribute(name) ?? "") === before) {
        element.setAttribute(name, now);
      }
    }
    return;
  }
  const walker = element.ownerDocument.createTreeWalker(
    element,
    NodeFilter.SHOW_TEXT,
  );
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (textOf(node.nodeValue ?? "") === before) node.nodeValue = now;
  }
}

export function seenIn(
  body: Element,
  records: Records,
  regions: readonly Region[] = [],
): Seen[] {
  const seen: Seen[] = [];
  const dialogOpen = body.querySelector(DIALOG) !== null;
  const sentences = new Set<Element>();
  const boxes = new Map<Element, Element>();
  const boxed = (element: Element) => {
    let box = boxes.get(element);
    if (!box) {
      box = boxOf(element);
      boxes.set(element, box);
    }
    return box;
  };
  const drawn = new Map<Element, boolean>();
  const isShown = (element: Element) => {
    const box = boxed(element);
    let answer = drawn.get(box);
    if (answer === undefined) {
      answer = isDrawn(box);
      drawn.set(box, answer);
    }
    return answer;
  };
  const add = (
    made: readonly Formatted[],
    element: Element,
    kind: TextKind,
    label = false,
  ) => {
    const box = boxed(element);
    const where = placeOf(box, regions, dialogOpen);
    for (const one of made) {
      seen.push({ ...one, kind, label, element: box, place: where });
    }
  };

  const walker = body.ownerDocument.createTreeWalker(
    body,
    NodeFilter.SHOW_TEXT,
  );
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const parent = node.parentElement;
    const text = textOf(node.nodeValue ?? "");
    if (!parent || text === "") continue;
    if (parent.closest("script, style") || !isShown(parent)) continue;
    if (isInside(node, sentences)) continue;
    const kind = parent.closest(ONLY_HEARD) ? "spoken" : "text";
    const made = records.shownAs(text);
    if (made.length > 0) {
      add(made, parent, kind);
      continue;
    }
    const sentence = sentenceAround(node, records, body);
    if (sentence) {
      sentences.add(sentence.element);
      add(sentence.made, sentence.element, kind);
    }
  }

  for (const element of body.querySelectorAll(WITH_ATTRIBUTE)) {
    if (!isShown(element)) continue;
    for (const [name, kind] of ATTRIBUTES) {
      const value = element.getAttribute(name);
      if (!value) continue;
      const made = records.shownAs(textOf(value));
      if (made.length > 0) add(made, element, kind, true);
    }
  }
  return seen.sort((one, other) =>
    one.element === other.element
      ? 0
      : one.element.compareDocumentPosition(other.element) &
          Node.DOCUMENT_POSITION_FOLLOWING
        ? -1
        : 1,
  );
}
