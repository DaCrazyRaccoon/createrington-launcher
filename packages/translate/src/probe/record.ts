import type { I18n } from "@lingui/core";

export type Values = Record<string, string | number>;

export interface Formatted {
  id: string;
  values: Values;
  output: string;
}

export interface Records {
  note(formatted: Formatted): void;
  shownAs(text: string): readonly Formatted[];
  shownInPiecesAs(text: string): readonly Formatted[];
  forget(isStale: (formatted: Formatted) => boolean): void;
}

const ELEMENT_MARK = /<\/?\d+\/?>/g;
const MOST_TEXTS = 20_000;
const NONE: readonly Formatted[] = [];

export function textOf(raw: string): string {
  return raw.replace(/\s+/g, " ").trim();
}

export function drawnTextOf(output: string): string {
  return textOf(output.replace(ELEMENT_MARK, ""));
}

function valuesOf(given: unknown): Values {
  if (typeof given !== "object" || given === null) return {};
  return Object.fromEntries(
    Object.entries(given).map(([name, value]) => [
      name,
      typeof value === "number" ? value : String(value),
    ]),
  );
}

function isSame(one: Formatted, other: Formatted): boolean {
  return (
    one.id === other.id &&
    JSON.stringify(one.values) === JSON.stringify(other.values)
  );
}

function kept(under: Map<string, Formatted[]>, text: string, made: Formatted) {
  const there = under.get(text);
  if (!there) {
    if (under.size >= MOST_TEXTS) {
      const oldest = under.keys().next();
      if (!oldest.done) under.delete(oldest.value);
    }
    under.set(text, [made]);
  } else if (!there.some((one) => isSame(one, made))) {
    there.push(made);
  }
}

function without(
  under: Map<string, Formatted[]>,
  isStale: (formatted: Formatted) => boolean,
) {
  for (const [text, made] of [...under]) {
    const fresh = made.filter((one) => !isStale(one));
    if (fresh.length === 0) under.delete(text);
    else if (fresh.length < made.length) under.set(text, fresh);
  }
}

export function recordsOf(): Records {
  const whole = new Map<string, Formatted[]>();
  const pieces = new Map<string, Formatted[]>();
  return {
    note(formatted) {
      const text = textOf(formatted.output);
      if (text === "") return;
      kept(whole, text, formatted);
      const stripped = drawnTextOf(formatted.output);
      if (stripped !== text && stripped !== "") {
        kept(pieces, stripped, formatted);
      }
    },
    shownAs: (text) => whole.get(text) ?? NONE,
    shownInPiecesAs: (text) => pieces.get(text) ?? NONE,
    forget(isStale) {
      without(whole, isStale);
      without(pieces, isStale);
    },
  };
}

type Format = (id: unknown, values?: unknown, options?: unknown) => string;

export function recordFormatting(i18n: I18n, records: Records): () => void {
  const target = i18n as unknown as { _: Format; t: Format };
  const format = target._;
  const alias = target.t;
  const recording: Format = (id, values, options) => {
    const output = format.call(i18n, id, values, options);
    const descriptor =
      typeof id === "object" && id !== null
        ? (id as { id?: unknown; values?: unknown })
        : null;
    const named = descriptor ? descriptor.id : id;
    if (typeof named === "string" && named !== "") {
      records.note({
        id: named,
        values: valuesOf(descriptor?.values ?? values),
        output,
      });
    }
    return output;
  };
  target._ = recording;
  target.t = recording;
  return () => {
    target._ = format;
    target.t = alias;
  };
}
