import type { I18n, Messages } from "@lingui/core";
import type { ProbeLink, Shown } from "../link";
import { drawnTextOf, recordFormatting, recordsOf, textOf } from "./record";
import {
  drawAgain,
  isInPieces,
  seenIn,
  WATCHED_ATTRIBUTES,
  type Region,
  type Seen,
} from "./scan";

export { linkOfProbe } from "../link";
export type { Region } from "./scan";

export const AROUND_THE_PAGE = "Sidebar and title bar";

export interface ProbeOptions {
  i18n: I18n;
  link: ProbeLink;
  language: string;
  regions?: readonly Region[];
  /** Draws the whole page again, at once: a text is formatted where it is drawn, so a changed message shows only then. */
  redraw: () => void;
  onLanguage: (code: string) => void;
  onLeave: () => void;
}

const RING = "data-translate-ring";
const RING_LOOK = `[${RING}] { outline: 2px solid var(--primary, #f5b301) !important; outline-offset: 3px; }`;
const SETTLE_MS = 80;
const TYPING_MS = 30;
const PLACE_ORDER = ["toast", "tooltip", "menu", "dialog", "page", "region"];

function rankOf(key: string): number {
  const at = PLACE_ORDER.findIndex((kind) => key.startsWith(kind));
  return at < 0 ? PLACE_ORDER.length : at;
}

export function shownOf(seen: readonly Seen[]): Shown[] {
  const rows = new Map<string, Shown & { had: Set<string> }>();
  for (const { id, kind, place, values } of seen) {
    const key = JSON.stringify(values);
    const row = rows.get(id);
    if (!row) {
      rows.set(id, { id, kind, place, values: [values], had: new Set([key]) });
      continue;
    }
    if (kind === "text") row.kind = "text";
    if (rankOf(place.key) < rankOf(row.place.key)) row.place = place;
    if (!row.had.has(key)) {
      row.had.add(key);
      row.values.push(values);
    }
  }
  return [...rows.values()].map(({ id, kind, place, values }) => ({
    id,
    kind,
    place,
    values,
  }));
}

function ringSheet(document: Document): (() => void) | null {
  if (typeof CSSStyleSheet !== "function" || !document.adoptedStyleSheets) {
    return null;
  }
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(RING_LOOK);
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  return () => {
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter(
      (other) => other !== sheet,
    );
  };
}

// A click picks the text it lands on, never what merely surrounds it: a list
// with a label of its own would otherwise answer for every text it does not know.
function isPickedBy(target: Element, one: Seen): boolean {
  if (!one.element.contains(target)) return false;
  const inside = textOf(one.element.textContent ?? "");
  if (one.label) return inside === "";
  return one.element === target || inside === drawnTextOf(one.output);
}

export function startProbe({
  i18n,
  link,
  language,
  regions = [],
  redraw,
  onLanguage,
  onLeave,
}: ProbeOptions): () => void {
  const body = document.body;
  const records = recordsOf();
  const format = i18n._.bind(i18n);
  const stopRecording = recordFormatting(i18n, records);
  const dropSheet = ringSheet(document);
  let seen: Seen[] = [];
  let sent = "";
  let selected: string | null = null;
  let settling: ReturnType<typeof setTimeout> | null = null;
  let typed: Messages = {};
  let showing: ReturnType<typeof setTimeout> | null = null;

  function ring() {
    for (const element of body.querySelectorAll(`[${RING}]`)) {
      element.removeAttribute(RING);
    }
    if (selected === null) return;
    for (const one of seen) {
      if (one.id === selected) one.element.setAttribute(RING, "");
    }
  }

  function look(always = false) {
    settling = null;
    seen = seenIn(body, records, regions);
    ring();
    const texts = shownOf(seen);
    const now = JSON.stringify(texts);
    if (!always && now === sent) return;
    sent = now;
    link.send({ type: "screen", texts });
  }

  function lookSoon() {
    settling ??= setTimeout(look, SETTLE_MS);
  }

  function showTyped() {
    showing = null;
    const messages = typed;
    typed = {};
    const ids = new Set(Object.keys(messages));
    const isTyped = (id: string) => ids.has(id);
    const before = seenIn(body, records, regions).filter((one) =>
      isTyped(one.id),
    );
    i18n.load(i18n.locale, messages);
    redraw();
    for (const one of before) {
      if (isInPieces(one) || !one.element.isConnected) continue;
      const now = i18n._(one.id, one.values);
      const readTheSame = records.shownAs(textOf(one.output));
      if (now === one.output || !readTheSame.every(({ id }) => isTyped(id))) {
        continue;
      }
      drawAgain(one, now);
    }
    records.forget(
      (made) =>
        isTyped(made.id) && format(made.id, made.values) !== made.output,
    );
    look();
  }

  const observer = new MutationObserver(lookSoon);
  observer.observe(body, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: WATCHED_ATTRIBUTES,
  });

  function textUnder(target: EventTarget | null): string | null {
    if (!(target instanceof Element)) return null;
    let nearest: Seen | null = null;
    for (const one of seen) {
      if (!isPickedBy(target, one)) continue;
      if (!nearest || nearest.element.contains(one.element)) nearest = one;
    }
    return nearest?.id ?? null;
  }

  function pick(event: MouseEvent) {
    if (!event.altKey) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.type !== "click") return;
    const id = textUnder(event.target);
    if (id === null) return;
    selected = id;
    ring();
    link.send({ type: "picked", id });
  }
  const PICKING = ["pointerdown", "mousedown", "click"] as const;
  for (const type of PICKING) document.addEventListener(type, pick, true);

  // On Windows a released Alt opens the window's system menu: the window
  // then ignores the pointer and swallows the next click.
  function keepAlt(event: KeyboardEvent) {
    if (event.key === "Alt") event.preventDefault();
  }
  const ALT = ["keydown", "keyup"] as const;
  for (const type of ALT) document.addEventListener(type, keepAlt, true);

  const stopListening = link.listen((message) => {
    if (message.type === "here") {
      link.send({ type: "ready", language });
      look(true);
    } else if (message.type === "select") {
      selected = message.id;
      ring();
      const first = seen.find((one) => one.id === selected);
      first?.element.scrollIntoView?.({ block: "nearest" });
    } else if (message.type === "language") {
      if (message.code !== language) onLanguage(message.code);
    } else if (message.type === "texts") {
      typed = { ...typed, ...message.messages };
      showing ??= setTimeout(showTyped, TYPING_MS);
    } else {
      onLeave();
    }
  });

  link.send({ type: "ready", language });
  lookSoon();

  return () => {
    if (settling !== null) clearTimeout(settling);
    if (showing !== null) clearTimeout(showing);
    observer.disconnect();
    for (const type of PICKING) document.removeEventListener(type, pick, true);
    for (const type of ALT) document.removeEventListener(type, keepAlt, true);
    stopListening();
    stopRecording();
    selected = null;
    ring();
    dropSheet?.();
    link.close();
  };
}
