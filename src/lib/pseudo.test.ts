import { setupI18n, type Messages } from "@lingui/core";
import { describe, expect, test } from "vitest";
import { pseudoOf } from "./pseudo";

function shown(
  messages: Messages,
  id: string,
  values?: Record<string, unknown>,
) {
  const i18n = setupI18n({
    locale: "en",
    messages: { en: pseudoOf(messages) },
  });
  return i18n._(id, values);
}

describe("pseudoOf", () => {
  test("accents a text and makes it about a third longer", () => {
    expect(shown({ a: "Close" }, "a")).toBe("Clósé~~");
    expect(shown({ a: ["Close"] }, "a")).toBe("Clósé~~");
  });

  test("leaves a value alone and keeps the space before it", () => {
    const messages: Messages = { a: ["Cannot download from ", ["site"]] };
    expect(shown(messages, "a", { site: "CurseForge" })).toBe(
      "Cánnót dównlóád fróm~~~~~~~ CurseForge",
    );
  });

  test("keeps the tags of an element and the number of a count", () => {
    expect(pseudoOf({ a: ["Delete <0>", ["name"], "</0> too"] })).toEqual({
      a: ["Délété~~~ <0>", ["name"], "</0> tóó~~"],
    });
    const counted: Messages = {
      a: [
        ["count", "plural", { one: ["#", " world"], other: ["#", " worlds"] }],
      ],
    };
    expect(shown(counted, "a", { count: 1 })).toBe("1 wórld~~");
    expect(shown(counted, "a", { count: 3 })).toBe("3 wórlds~~~");
  });

  test("leaves a number format and an empty text alone", () => {
    expect(pseudoOf({ a: [["n", "number"], " "], b: "" })).toEqual({
      a: [["n", "number"], " "],
      b: "",
    });
  });
});
