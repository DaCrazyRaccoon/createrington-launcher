export interface Token {
  label: string;
  open: string;
  close: string;
}

export interface Typed {
  text: string;
  caret: number;
}

const VALUE = /\{(\w+)\}/g;
const ELEMENT = /<(\d+)(\/?)>/g;

/** What a translation of the English has to carry, in the order the English has it: its values, and the marks of its elements. */
export function tokensOf(english: string): Token[] {
  const values = [...english.matchAll(VALUE)].map(([value]) => ({
    label: value,
    open: value,
    close: "",
  }));
  const elements = [...english.matchAll(ELEMENT)].map(([mark, index, alone]) =>
    alone
      ? { label: mark, open: mark, close: "" }
      : { label: `<${index}>…</${index}>`, open: mark, close: `</${index}>` },
  );
  const seen = new Set<string>();
  return [...values, ...elements].filter(
    ({ label }) => !seen.has(label) && seen.add(label),
  );
}

/** The text with a token put in at the selection. A value takes the selection's place, a pair of marks goes around it. */
export function withToken(
  text: string,
  start: number,
  end: number,
  { open, close }: Token,
): Typed {
  const before = text.slice(0, start);
  if (close !== "") {
    const wrapped = `${before}${open}${text.slice(start, end)}${close}`;
    return { text: wrapped + text.slice(end), caret: wrapped.length };
  }
  const gap = before !== "" && !/\s$/.test(before) ? " " : "";
  const put = `${before}${gap}${open}`;
  return { text: put + text.slice(end), caret: put.length };
}
