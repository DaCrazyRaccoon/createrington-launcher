import type { Fault } from "./problems.mjs";

const all = new Intl.ListFormat("en", { type: "conjunction" });
const whole = new Intl.NumberFormat("en");

export function numberLabel(count: number): string {
  return whole.format(count);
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

export function problemOf(fault: Fault): string {
  switch (fault.kind) {
    case "braces":
      return "A brace opens or closes without its pair. A value goes in with its button under the box.";
    case "values":
      return problemOfValues(fault.wanted, fault.given);
    case "elements":
      return "The marks like <0> and </0> differ from the English. They wrap the words the launcher draws in its own way, so the translation keeps every one of them.";
    default:
      return `The English has no such address: ${fault.added.join(", ")}. A translation adds none.`;
  }
}
