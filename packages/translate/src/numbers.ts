export interface NumberForm {
  /** The name the file has for the form: "one", "few", "other", or an exact number like "=0". */
  key: string;
  /** The whole numbers that use it, like "2, 3, 4". */
  label: string;
  /** One of those numbers, to show what a box makes. */
  sample: number;
}

export const LAST = "other";

const ORDER = ["zero", "one", "two", "few", "many", LAST];
const SMALL = 200;
const LARGE = [1_000, 10_000, 100_000, 1_000_000, 2_000_000];
const NAMED = 3;
const english = new Intl.NumberFormat("en");

export function exactOf(key: string): number | null {
  if (!key.startsWith("=")) return null;
  const count = Number(key.slice(1));
  return Number.isInteger(count) ? count : null;
}

/** The keys of the filled forms in the order a file has them: exact numbers first, then the forms of the language. */
export function keysIn(forms: Readonly<Record<string, string>>): string[] {
  const filled = Object.keys(forms).filter((key) => forms[key] !== "");
  const exact = filled
    .filter((key) => exactOf(key) !== null)
    .sort((one, other) => Number(exactOf(one)) - Number(exactOf(other)));
  const named = filled
    .filter((key) => exactOf(key) === null)
    .sort((one, other) => ORDER.indexOf(one) - ORDER.indexOf(other));
  return [...exact, ...named];
}

const known = new Map<string, NumberForm[]>();

/** The forms a language has for whole numbers, after the exact numbers a text has words for. A form only fractions use ("many" in Slovak) is not one of them. */
export function numberFormsOf(
  language: string,
  exact: readonly string[] = [],
): NumberForm[] {
  const key = `${language} ${exact.join(" ")}`;
  const before = known.get(key);
  if (before) return before;
  const rules = new Intl.PluralRules(language);
  const numbers = exact.map(exactOf).filter((count) => count !== null);
  const taken = new Set(numbers);
  const using = new Map<string, number[]>();
  for (const count of [...Array(SMALL + 1).keys(), ...LARGE]) {
    if (taken.has(count)) continue;
    const form = rules.select(count);
    using.set(form, [...(using.get(form) ?? []), count]);
  }
  const forms = [
    ...[...taken]
      .sort((one, other) => one - other)
      .map((count) => ({
        key: `=${count}`,
        label: english.format(count),
        sample: count,
      })),
    ...ORDER.flatMap((form) => {
      const counts = using.get(form);
      if (!counts) return [];
      const named = counts
        .slice(0, NAMED)
        .map((count) => english.format(count));
      return {
        key: form,
        label: `${named.join(", ")}${counts.length > NAMED ? " …" : ""}`,
        sample: counts[1] ?? counts[0],
      };
    }),
  ];
  known.set(key, forms);
  return forms;
}

/** The box a number belongs to. */
export function boxOf(
  language: string,
  count: number,
  exact: readonly string[],
): string {
  const own = `=${count}`;
  return exact.includes(own)
    ? own
    : new Intl.PluralRules(language).select(count);
}

/** The words a number takes: its own box when that is filled, else the last one. */
export function wordsFor(
  forms: Readonly<Record<string, string>>,
  language: string,
  count: number,
): string {
  const exact = Object.keys(forms).filter(
    (key) => exactOf(key) !== null && forms[key] !== "",
  );
  return forms[boxOf(language, count, exact)] || forms[LAST] || "";
}
