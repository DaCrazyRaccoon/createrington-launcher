import { parse, type Select, type Token } from "@messageformat/parser";
import { fieldOf } from "./apostrophes";
import { madeOf } from "./made";
import {
  boxOf,
  exactOf,
  keysIn,
  LAST,
  numberFormsOf,
  wordsFor,
  type NumberForm,
} from "./numbers";
import type { Values } from "./probe/record";
import { faultsOf, type Fault } from "./problems.mjs";

/** The texts of the boxes of one number, by form ("one", "few", "other") or exact number ("=0"). */
export type Forms = Readonly<Record<string, string>>;

/** A counted text as a translator writes it: words for a number, and a sentence. */
export interface Counted {
  /** The number the sentence changes with, `null` when the sentence is one box. */
  by: string | null;
  /** The words of each number the sentence names. */
  parts: Readonly<Record<string, Forms>>;
  /** The boxes of the sentence, kept apart for each number it can change with. */
  sentence: Readonly<Record<string, Forms>>;
}

export interface Shape {
  /** The English as boxes. */
  english: Counted;
  /** The numbers the English counts, in its order. */
  numbers: readonly string[];
  /** The exact numbers the English has words for, like "=0". */
  exact: readonly string[];
}

export interface BoxFault {
  kind: "box";
  /** The number whose words the box holds, `null` for a box of the sentence. */
  part: string | null;
  /** The form the box is for, `null` for the one box of a sentence that changes with nothing. */
  form: string | null;
  missing: string[];
}

export type CountedFault = Fault | BoxFault;

export type Preview =
  | { kind: "makes"; text: string; seen: boolean }
  | { kind: "last"; text: string }
  | { kind: "english"; text: string };

/** A counted text being written: its English, its boxes, and what the launcher shows of it right now. */
export interface Counting {
  english: string;
  shape: Shape;
  model: Counted;
  language: string;
  screen: readonly Values[];
}

const ALONE = "";
const ONE = 1;
const SEVERAL = 5;
const MOST_TRIES = 4;
const NAMED = /\{(\w+)\}/g;
const NAMED_OR_NUMBER = /\{(\w+)\}|#/g;
const MARK = /<\/?\d+\/?>/g;

const isPlural = (token: Token): token is Select => token.type === "plural";

const twice = (apostrophes: string) => apostrophes + apostrophes;

// An apostrophe right before a brace or a number sign opens a quote, so one
// that is a letter of the text is written twice there.
function quoted(text: string, counting: boolean, markFollows: boolean): string {
  return text
    .replace(markFollows ? /'+(?=[{}#])|'+$/g : /'+(?=[{}#])/g, twice)
    .replace(counting ? /[{}#]+/g : /[{}]+/g, "'$&'");
}

function textIn(
  tokens: readonly Token[],
  counting: boolean,
  parts: Map<string, Forms> | null,
): string | null {
  let text = "";
  for (const [at, token] of tokens.entries()) {
    if (token.type === "content") {
      text += quoted(token.value, counting, at + 1 < tokens.length);
    } else if (token.type === "argument") text += `{${token.arg}}`;
    else if (token.type === "octothorpe") text += "#";
    else if (isPlural(token) && parts && !token.pluralOffset) {
      const words: Record<string, string> = {};
      for (const form of token.cases) {
        const inside = textIn(form.tokens, true, null);
        if (inside === null) return null;
        words[form.key] = inside;
      }
      const before = parts.get(token.arg);
      if (before && JSON.stringify(before) !== JSON.stringify(words)) {
        return null;
      }
      parts.set(token.arg, words);
      text += `{${token.arg}}`;
    } else return null;
  }
  return text;
}

/** A message of the file as boxes, `null` when it counts nothing or the boxes cannot hold it. */
export function countedOf(message: string): Counted | null {
  let tokens: Token[];
  try {
    tokens = parse(message);
  } catch {
    return null;
  }
  const counts = tokens.filter(isPlural);
  if (counts.length === 0) return null;
  const parts = new Map<string, Forms>();
  if (counts.length > 1) {
    const text = textIn(tokens, false, parts);
    if (text === null) return null;
    return {
      by: null,
      parts: Object.fromEntries(parts),
      sentence: { [ALONE]: { [LAST]: text } },
    };
  }
  const [count] = counts;
  if (count.pluralOffset) return null;
  const at = tokens.indexOf(count);
  const forms: Record<string, string> = {};
  for (const form of count.cases) {
    const around = [
      ...tokens.slice(0, at),
      ...form.tokens,
      ...tokens.slice(at + 1),
    ];
    const text = textIn(around, true, parts);
    if (text === null) return null;
    forms[form.key] = text;
  }
  if (parts.has(count.arg)) return null;
  return {
    by: count.arg,
    parts: Object.fromEntries(parts),
    sentence: { [count.arg]: forms },
  };
}

const shapes = new Map<string, Shape | null>();

/** How an English text counts, `null` when it counts nothing or the boxes cannot hold it. */
export function shapeOf(english: string): Shape | null {
  const before = shapes.get(english);
  if (before !== undefined) return before;
  const model = countedOf(english);
  const forms = model
    ? [...Object.values(model.sentence), ...Object.values(model.parts)]
    : [];
  const shape = model && {
    english: model,
    numbers: [
      ...(model.by === null ? [] : [model.by]),
      ...Object.keys(model.parts),
    ],
    exact: [
      ...new Set(
        forms.flatMap((one) =>
          Object.keys(one).filter((key) => exactOf(key) !== null),
        ),
      ),
    ],
  };
  shapes.set(english, shape);
  return shape;
}

export function blankOf(shape: Shape): Counted {
  return { by: shape.english.by, parts: {}, sentence: {} };
}

/** The numbers that have words of their own: every number the English counts but the one the sentence changes with, and any other the translation gave words. */
export function partsOf(shape: Shape, model: Counted): string[] {
  const written = Object.keys(model.parts).filter(
    (name) =>
      !shape.numbers.includes(name) &&
      Object.values(model.parts[name]).some((text) => text !== ""),
  );
  return [...shape.numbers, ...written].filter((name) => name !== model.by);
}

/** Whether no box holds a text, the boxes of a number the sentence changed with before included. */
export function isEmpty(model: Counted): boolean {
  return [...Object.values(model.parts), ...Object.values(model.sentence)]
    .flatMap((forms) => Object.values(forms))
    .every((text) => text === "");
}

export function sentenceOf(model: Counted): Forms {
  return model.sentence[model.by ?? ALONE] ?? {};
}

export function wordsOf(model: Counted, part: string | null): Forms {
  return part === null ? sentenceOf(model) : (model.parts[part] ?? {});
}

/** The forms a group of boxes has: the one box of a sentence that changes with nothing, else the forms of the language after the exact numbers the text or the translation has words for. */
export function formsIn(
  { shape, model, language }: Counting,
  part: string | null,
): NumberForm[] {
  if (part === null && model.by === null) {
    return [{ key: LAST, label: "", sample: 0 }];
  }
  const typed = Object.keys(wordsOf(model, part)).filter(
    (key) => exactOf(key) !== null,
  );
  const english = Object.keys(wordsOf(shape.english, part)).filter(
    (key) => exactOf(key) !== null,
  );
  return numberFormsOf(language, [...new Set([...english, ...typed])]);
}

export function withBox(
  model: Counted,
  part: string | null,
  form: string,
  text: string,
): Counted {
  const forms = { ...wordsOf(model, part), [form]: text };
  return part === null
    ? { ...model, sentence: { ...model.sentence, [model.by ?? ALONE]: forms } }
    : { ...model, parts: { ...model.parts, [part]: forms } };
}

/** A counted text is translated when the last box of every group is filled: an empty box uses the last one. */
export function isWhole(shape: Shape, model: Counted): boolean {
  return [null, ...partsOf(shape, model)].every(
    (part) => (wordsOf(model, part)[LAST] ?? "") !== "",
  );
}

function counting(name: string, forms: Forms): string {
  const cases = keysIn(forms).map((key) => `${key} {${forms[key]}}`);
  return `{${name}, plural, ${cases.join(" ")}}`;
}

/** The braces of the file for the boxes, empty while the text is not whole. */
export function writtenOf(shape: Shape, model: Counted): string {
  if (!isWhole(shape, model)) return "";
  const parts = partsOf(shape, model);
  const withWords = (text: string) =>
    parts.reduce(
      (all, name) =>
        all.split(`{${name}}`).join(counting(name, wordsOf(model, name))),
      text,
    );
  const forms = sentenceOf(model);
  if (model.by === null) return withWords(forms[LAST]);
  return counting(
    model.by,
    Object.fromEntries(
      keysIn(forms).map((key) => [key, withWords(forms[key])]),
    ),
  );
}

function carriedBy(forms: Forms): string[] {
  const texts = Object.values(forms).filter((text) => text !== "");
  const [first = ""] = texts;
  const tokens = [...first.matchAll(NAMED), ...first.matchAll(MARK)].map(
    ([token]) => token,
  );
  return [...new Set(tokens)].filter((token) =>
    texts.every((text) => text.includes(token)),
  );
}

/** What a box has to carry: the numbers that have words of their own, and the values and marks every form of the English carries there. */
export function neededIn(
  shape: Shape,
  model: Counted,
  part: string | null,
): string[] {
  if (part !== null) return carriedBy(wordsOf(shape.english, part));
  const named = partsOf(shape, model).map((name) => `{${name}}`);
  const carried = carriedBy(sentenceOf(shape.english)).filter(
    (token) => token !== `{${model.by}}` && !named.includes(token),
  );
  return [...named, ...carried];
}

function onlyUnknown(fault: Fault): Fault[] {
  if (fault.kind !== "values") return fault.kind === "elements" ? [] : [fault];
  const wanted = fault.wanted.filter((name) => fault.given.includes(name));
  return wanted.length === fault.given.length ? [] : [{ ...fault, wanted }];
}

/** What is wrong with the boxes: a filled box that lost what it has to carry, and what the check of the file finds in the braces they make. */
export function faultsOfCounted(
  english: string,
  shape: Shape,
  model: Counted,
): CountedFault[] {
  const boxes: BoxFault[] = [];
  for (const part of [...partsOf(shape, model), null]) {
    const needed = neededIn(shape, model, part);
    const forms = wordsOf(model, part);
    for (const form of keysIn(forms)) {
      const missing = needed.filter((token) => !forms[form].includes(token));
      if (missing.length === 0) continue;
      const alone = part === null && model.by === null;
      boxes.push({ kind: "box", part, form: alone ? null : form, missing });
    }
  }
  const written = writtenOf(shape, model);
  const inFile = written === "" ? [] : faultsOf(english, written);
  return boxes.length === 0
    ? inFile
    : [...boxes, ...inFile.flatMap(onlyUnknown)];
}

/** What a box's text makes: `#` is its number, a number with words of its own is those words, a value is what the launcher has for it. */
export function madeIn(
  text: string,
  count: number | null,
  { shape, model, language }: Counting,
  values: Values,
): string {
  const parts = partsOf(shape, model);
  const shown = new Intl.NumberFormat(language);
  const filled = (
    within: string,
    own: number | null,
    named: string[],
  ): string =>
    fieldOf(within).shown.replace(
      NAMED_OR_NUMBER,
      (token, name?: string): string => {
        if (name === undefined) return own === null ? token : shown.format(own);
        if (named.includes(name)) {
          const of = Number(values[name]);
          const words = wordsFor(wordsOf(model, name), language, of);
          return words === "" ? `${shown.format(of)} …` : filled(words, of, []);
        }
        return name in values ? String(values[name]) : token;
      },
    );
  return filled(text, count, parts);
}

/** The numbers the sentence can change with: the one the English counts by, and every other value the launcher gives as a number. While the launcher does not show the text, which of its values are numbers is not known, and every one of them is offered. */
export function countersOf({
  english,
  shape,
  model,
  screen,
}: Counting): string[] {
  const own = shape.english.by;
  if (own === null) return [];
  const [first] = screen;
  const given = first
    ? Object.keys(first).filter((name) => typeof first[name] === "number")
    : [...english.matchAll(NAMED)]
        .map(([, name]) => name)
        .filter((name) => !shape.numbers.includes(name));
  return [
    ...new Set([own, ...given, ...(model.by === null ? [] : [model.by])]),
  ];
}

function lastSample(language: string): number {
  const forms = numberFormsOf(language);
  return forms[forms.length - 1].sample;
}

function numbersOf({ shape, model }: Counting): string[] {
  return [...(model.by === null ? [] : [model.by]), ...partsOf(shape, model)];
}

function valuesWith(
  counted: Counting,
  base: Values | undefined,
  more: Values = {},
): Values {
  const values: Values = { ...base };
  for (const name of [...counted.shape.numbers, ...numbersOf(counted)]) {
    if (typeof values[name] !== "number") {
      values[name] = lastSample(counted.language);
    }
  }
  return { ...values, ...more };
}

function englishFor(english: string, values: Values): string {
  const unknown = Object.fromEntries(
    [...english.matchAll(NAMED)].map(([token, name]) => [name, token]),
  );
  return madeOf(english, "en", { ...unknown, ...values }) ?? english;
}

/** What the whole text makes for the values: the boxes when it is whole, else the English it stays. */
export function madeFor(counted: Counting, values: Values): string {
  const { english, shape, model, language } = counted;
  if (!isWhole(shape, model)) return englishFor(english, values);
  const forms = sentenceOf(model);
  if (model.by === null) return madeIn(forms[LAST], null, counted, values);
  const count = Number(values[model.by]);
  return madeIn(wordsFor(forms, language, count), count, counted, values);
}

/** What the whole text makes with what the launcher shows of it right now, or with a number of the last form. */
export function sampleOf(counted: Counting): string {
  return madeFor(counted, valuesWith(counted, counted.screen[0]));
}

/** The line under a box: what it makes with a number of its form, one from the launcher's screen when there is one. */
export function previewOf(
  counted: Counting,
  part: string | null,
  form: NumberForm,
): Preview | null {
  const { english, model, language, screen } = counted;
  const forms = wordsOf(model, part);
  const name = part ?? model.by;
  const exact = formsIn(counted, part)
    .map((one) => one.key)
    .filter((key) => exactOf(key) !== null);
  const seen =
    name === null
      ? undefined
      : screen.find((values) => {
          const count = values[name];
          return (
            typeof count === "number" &&
            boxOf(language, count, exact) === form.key
          );
        });
  const sampled = Object.fromEntries(
    [...counted.shape.numbers, ...numbersOf(counted)].map((one) => [
      one,
      one === name ? form.sample : lastSample(language),
    ]),
  );
  const values = valuesWith(
    counted,
    seen ?? screen[0],
    name === null || seen ? {} : sampled,
  );
  const count = name === null ? null : Number(values[name]);
  const own = forms[form.key] ?? "";
  if (own !== "") {
    return {
      kind: "makes",
      text: madeIn(own, count, counted, values),
      seen: seen !== undefined && part === null,
    };
  }
  const last = forms[LAST] ?? "";
  if (last !== "" && form.key !== LAST) {
    return { kind: "last", text: madeIn(last, count, counted, values) };
  }
  return part === null
    ? { kind: "english", text: englishFor(english, values) }
    : null;
}

export interface Try {
  label: string;
  made: string;
}

/** What a text with two numbers or more makes for a few of them together, the ones on the launcher's screen first. */
export function triesOf(counted: Counting): Try[] {
  const names = numbersOf(counted);
  if (names.length < 2) return [];
  const samples = numberFormsOf(counted.language).map((form) => form.sample);
  const last = samples.length - 1;
  const picks = [
    names.map(() => 0),
    names.map((_, at) => (at === 0 ? 0 : last)),
    names.map((_, at) => (at === 0 ? Math.min(1, last) : last)),
    names.map(() => last),
  ];
  const all = [
    ...counted.screen.map((values) => valuesWith(counted, values)),
    ...picks.map((pick) =>
      valuesWith(
        counted,
        counted.screen[0],
        Object.fromEntries(names.map((name, at) => [name, samples[pick[at]]])),
      ),
    ),
  ];
  const tries = new Map<string, Try>();
  for (const values of all) {
    const label = names.map((name) => values[name]).join(", ");
    if (!tries.has(label)) {
      tries.set(label, { label, made: madeFor(counted, values) });
    }
  }
  return [...tries.values()].slice(0, MOST_TRIES);
}

/** The English as the launcher draws it, for the exact numbers it has words for, for one, and for several. */
export function englishLines(
  english: string,
  shape: Shape,
  screen: readonly Values[],
): string[] {
  const [base = {}] = screen;
  const all = (count: number): Values =>
    Object.fromEntries(
      Object.entries(base).map(([name, value]) => [
        name,
        typeof value === "number" ? count : value,
      ]),
    );
  const counts = (count: number) =>
    Object.fromEntries(shape.numbers.map((name) => [name, count]));
  const seenSeveral = shape.numbers.every(
    (name) => typeof base[name] === "number" && base[name] !== ONE,
  );
  const lines = [...shape.exact.map((key) => Number(exactOf(key))), ONE].map(
    (count) => englishFor(english, { ...all(count), ...counts(count) }),
  );
  lines.push(
    englishFor(english, seenSeveral ? base : { ...base, ...counts(SEVERAL) }),
  );
  return [...new Set(lines)];
}

/** A counted text in one line, as the list shows it: the words for several, with `#` where the number goes. */
export function shortOf(shape: Shape, model: Counted): string {
  const last = (part: string | null) => wordsOf(model, part)[LAST] ?? "";
  return last(null).replace(NAMED, (token, name: string) =>
    partsOf(shape, model).includes(name) && last(name) !== ""
      ? last(name)
      : token,
  );
}
