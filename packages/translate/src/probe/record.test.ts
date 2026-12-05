import { setupI18n } from "@lingui/core";
import { describe, expect, test } from "vitest";
import { recordFormatting, recordsOf, textOf } from "./record";

function english() {
  return setupI18n({
    locale: "en",
    messages: {
      en: {
        hello: "Hello {name}",
        files: "{count, plural, one {# file} other {# files}}",
        needs: "<0>{mod}</0> requires it",
      },
    },
  });
}

describe("recordFormatting", () => {
  test("keeps what a text was formatted to, with its values", () => {
    const i18n = english();
    const records = recordsOf();
    recordFormatting(i18n, records);

    expect(i18n._("hello", { name: "Alex" })).toBe("Hello Alex");
    expect(i18n._({ id: "files", values: { count: 3 } })).toBe("3 files");
    i18n.t("hello", { name: "Steve" });

    expect(records.shownAs("Hello Alex")).toEqual([
      { id: "hello", values: { name: "Alex" }, output: "Hello Alex" },
    ]);
    expect(records.shownAs("3 files")).toEqual([
      { id: "files", values: { count: 3 }, output: "3 files" },
    ]);
    expect(records.shownAs("Hello Steve")).toHaveLength(1);
    expect(records.shownAs("Hello")).toEqual([]);
  });

  test("finds a sentence by its text without the element marks", () => {
    const i18n = english();
    const records = recordsOf();
    recordFormatting(i18n, records);

    i18n._("needs", { mod: "Create" });

    expect(records.shownInPiecesAs("Create requires it")).toEqual([
      {
        id: "needs",
        values: { mod: "Create" },
        output: "<0>Create</0> requires it",
      },
    ]);
    expect(records.shownInPiecesAs("Hello Alex")).toEqual([]);
  });

  test("stops when it is let go", () => {
    const i18n = english();
    const records = recordsOf();
    const stop = recordFormatting(i18n, records);
    stop();

    expect(i18n._("hello", { name: "Alex" })).toBe("Hello Alex");
    expect(i18n.t("hello", { name: "Alex" })).toBe("Hello Alex");
    expect(records.shownAs("Hello Alex")).toEqual([]);
  });

  test("keeps one record for a text formatted twice", () => {
    const i18n = english();
    const records = recordsOf();
    recordFormatting(i18n, records);

    i18n._("hello", { name: "Alex" });
    i18n._("hello", { name: "Alex" });

    expect(records.shownAs("Hello Alex")).toHaveLength(1);
  });
});

test("textOf reads a text as the screen shows it", () => {
  expect(textOf("  Two\n   words ")).toBe("Two words");
});
