import { expect, test } from "vitest";
import { tokensOf, withToken } from "./putting-in";

test("lists the values of a text once, then the marks of its elements", () => {
  expect(tokensOf("v{version} · {channel}").map(({ label }) => label)).toEqual([
    "{version}",
    "{channel}",
  ]);
  expect(
    tokensOf("{name} or <0>{name}</0>, then <1/>").map(({ label }) => label),
  ).toEqual(["{name}", "<0>…</0>", "<1/>"]);
  expect(tokensOf("Reset")).toEqual([]);
});

test("puts a value in exactly at the caret", () => {
  const [version] = tokensOf("v{version}");

  expect(withToken("v", 1, 1, version)).toEqual({
    text: "v{version}",
    caret: 10,
  });
  expect(withToken("Stiahnuť  !", 9, 9, version)).toEqual({
    text: "Stiahnuť {version} !",
    caret: 18,
  });
  expect(withToken("", 0, 0, version)).toEqual({
    text: "{version}",
    caret: 9,
  });
});

test("puts a value in place of the selection", () => {
  const [version] = tokensOf("Download {version}");

  expect(withToken("Stiahnuť 1.2.3!", 9, 14, version).text).toBe(
    "Stiahnuť {version}!",
  );
});

test("puts the marks of an element around the selection", () => {
  const [, marks] = tokensOf("Delete <0>{replaced}</0>");

  expect(withToken("Odstráňte starý súbor", 10, 15, marks)).toEqual({
    text: "Odstráňte <0>starý</0> súbor",
    caret: 22,
  });
});

test("leaves the caret between the marks of an element when nothing is selected", () => {
  const [, marks] = tokensOf("Delete <0>{replaced}</0>");

  expect(withToken("ab", 1, 1, marks)).toEqual({
    text: "a<0></0>b",
    caret: 4,
  });
});
