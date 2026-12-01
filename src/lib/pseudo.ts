import type { Messages } from "@lingui/core";

const LONGER_BY = 0.35;
const KEPT_AS_IT_IS = /(<\/?\d+\/?>|#)/;
const VOWEL = /[aeiouAEIOU]/g;
const ACCENTED: Record<string, string> = {
  a: "á",
  e: "é",
  i: "í",
  o: "ó",
  u: "ú",
  A: "Á",
  E: "É",
  I: "Í",
  O: "Ó",
  U: "Ú",
};

function stretched(text: string): string {
  const words = text.trimEnd();
  if (words.trim() === "") return text;
  const padding = "~".repeat(Math.ceil(words.trim().length * LONGER_BY));
  const accented = words.replace(VOWEL, (vowel) => ACCENTED[vowel] ?? vowel);
  return `${accented}${padding}${text.slice(words.length)}`;
}

function pseudoText(text: string): string {
  return text
    .split(KEPT_AS_IT_IS)
    .map((piece, index) => (index % 2 === 1 ? piece : stretched(piece)))
    .join("");
}

function pseudoForms(forms: unknown): unknown {
  if (typeof forms !== "object" || forms === null) return forms;
  return Object.fromEntries(
    Object.entries(forms).map(([form, parts]) => [form, pseudoParts(parts)]),
  );
}

function pseudoParts(parts: unknown): unknown {
  if (typeof parts === "string") return pseudoText(parts);
  if (!Array.isArray(parts)) return parts;
  return parts.map((part: unknown) => {
    if (typeof part === "string") return pseudoText(part);
    if (!Array.isArray(part)) return part;
    const [name, kind, forms] = part as unknown[];
    return part.length < 3 ? part : [name, kind, pseudoForms(forms)];
  });
}

export function pseudoOf(messages: Messages): Messages {
  return Object.fromEntries(
    Object.entries(messages).map(([id, message]) => [id, pseudoParts(message)]),
  ) as Messages;
}
