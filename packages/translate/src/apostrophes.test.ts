import { parse } from "@messageformat/parser";
import { expect, test } from "vitest";
import { fieldOf, lettersOf, messageOfLetters } from "./apostrophes";

const read = (message: string) =>
  parse(message).map((token) =>
    token.type === "content" ? token.value : `{${"arg" in token && token.arg}}`,
  );

test("the format takes an apostrophe before a value for a quote once another follows", () => {
  expect(read("l'{name} d'{place}")).toEqual(["l{name} d", "{place}"]);
  expect(read("l''{name} d''{place}")).toEqual([
    "l'",
    "{name}",
    " d'",
    "{place}",
  ]);
});

test("writes an apostrophe before a brace or a number sign twice, and leaves the others", () => {
  expect(messageOfLetters("'{name}' isn't here")).toBe("''{name}' isn't here");
  expect(messageOfLetters("l'{name} d'{place}")).toBe("l''{name} d''{place}");
  expect(messageOfLetters("x'# y")).toBe("x''# y");
  expect(messageOfLetters("{name}'s world")).toBe("{name}'s world");
  expect(messageOfLetters("it's")).toBe("it's");
  expect(messageOfLetters("'}")).toBe("''}");
});

test("writes apostrophes in a row twice, which the format reads as half as many", () => {
  expect(messageOfLetters("a''b")).toBe("a''''b");
  expect(read(messageOfLetters("a''b"))).toEqual(["a''b"]);
  expect(messageOfLetters("a''{name}")).toBe("a''''{name}");
});

test("reads a message back as it was typed", () => {
  for (const typed of [
    "'{name}' isn't here",
    "l'{name} d'{place}",
    "x'# y, z'{size}",
    "it's {name}'s",
    "a''b '' '",
    "'{name}'",
    "<0>l'{name}</0> isn't",
  ]) {
    expect(lettersOf(messageOfLetters(typed))).toBe(typed);
  }
  expect(lettersOf("l''{name}")).toBe("l'{name}");
  expect(lettersOf("l'{name}")).toBe("l'{name}");
  expect(lettersOf("a''b")).toBe("a'b");
});

test("a typed text never quotes, whatever is typed", () => {
  for (const typed of ["'{'", "l'{name}'", "'#'", "'}'{", "''{'"]) {
    const message = messageOfLetters(typed);
    expect(lettersOf(message)).toBe(typed);
  }
  expect(read(messageOfLetters("l'{name}'"))).toEqual(["l'", "{name}", "'"]);
});

test("shows a message that quotes a brace as the file has it, and writes it back untouched", () => {
  expect(lettersOf("Use '{' and '}'")).toBeNull();
  expect(lettersOf("{count, plural, other {'#' # items}}")).toBeNull();

  const quoting = fieldOf("Use '{' and '}'");
  expect(quoting.shown).toBe("Use '{' and '}'");
  expect(quoting.messageOf("Use '{'")).toBe("Use '{'");

  const plain = fieldOf("l''{name}");
  expect(plain.shown).toBe("l'{name}");
  expect(plain.messageOf("l'{name} isn't")).toBe("l''{name} isn't");
});
