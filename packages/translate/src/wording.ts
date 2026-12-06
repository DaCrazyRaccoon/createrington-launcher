import type { Entry } from "./catalogue";
import type { BoxFault, CountedFault } from "./counted";
import { exactOf, numberFormsOf } from "./numbers";

const all = new Intl.ListFormat("en", { type: "conjunction" });
const whole = new Intl.NumberFormat("en");

export function numberLabel(count: number): string {
  return whole.format(count);
}

/** A count with the words for it: `one` for exactly one, `other` for any other number. */
export function countedLabel(
  count: number,
  one: string,
  other: string,
): string {
  return `${numberLabel(count)} ${count === 1 ? one : other}`;
}

/** What the row of a text says when others read the same in English. The others are named when each has a context to name it by. */
export function alikeLine(others: readonly Entry[], onScreen: boolean): string {
  const contexts = others.flatMap(({ context }) => context ?? []);
  const named = contexts.length === others.length;
  const same = `Reads the same in English as ${countedLabel(others.length, "other text", "other texts")}`;
  const which = named ? `${same}: ${contexts.join(", ")}.` : `${same}.`;
  return onScreen
    ? `${which} The launcher cannot tell which one it shows, so all are listed until their translations differ.`
    : which;
}

function valuesNamed(names: readonly string[]): string {
  return all.format(names.map((name) => `{${name}}`));
}

function problemOfValues(wanted: string[], given: string[]): string {
  const missing = wanted.filter((name) => !given.includes(name));
  const unknown = given.filter((name) => !wanted.includes(name));
  const problems: string[] = [];
  if (missing.length > 0) {
    problems.push(
      `${valuesNamed(missing)} ${missing.length === 1 ? "is" : "are"} missing. The launcher puts a value there, so the translation needs it too.`,
    );
  }
  if (unknown.length > 0) {
    problems.push(
      `${valuesNamed(unknown)} ${unknown.length === 1 ? "is" : "are"} not a value of this text.`,
    );
  }
  return problems.join(" ");
}

function problemOfBox({ part, form, missing }: BoxFault, language: string) {
  const exact = form !== null && exactOf(form) !== null ? [form] : [];
  const numbers = numberFormsOf(language, exact).find(
    (one) => one.key === form,
  )?.label;
  const box = numbers ? `the box for ${numbers}` : "the sentence";
  const where = part === null ? box : `the words for {${part}}, ${box}`;
  return `${all.format(missing)} ${missing.length === 1 ? "is" : "are"} missing from ${where}. The launcher puts something there, so the translation needs it too.`;
}

export function problemOf(fault: CountedFault, language: string): string {
  switch (fault.kind) {
    case "braces":
      return "A brace opens or closes without its pair.";
    case "values":
      return problemOfValues(fault.wanted, fault.given);
    case "elements":
      return "The marks like <0> and </0> differ from the English.";
    case "box":
      return problemOfBox(fault, language);
    default:
      return `The English has no such address: ${fault.added.join(", ")}. A translation adds none.`;
  }
}
