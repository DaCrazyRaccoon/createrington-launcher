import { describe, expect, test } from "vitest";
import { hasContent, trimmed, type RichInline } from "./nodes";

const text = (value: string): RichInline => ({ kind: "text", text: value });
const BREAK: RichInline = { kind: "break" };
const PICTURE: RichInline = {
  kind: "image",
  url: "https://cdn.modrinth.com/a.png",
  alt: "",
};

describe("hasContent", () => {
  test("is true for text, code and a picture", () => {
    expect(hasContent([text("Sodium")])).toBe(true);
    expect(hasContent([{ kind: "code", text: "/reload" }])).toBe(true);
    expect(hasContent([PICTURE])).toBe(true);
  });

  test("is false for nothing but space and line breaks", () => {
    expect(hasContent([])).toBe(false);
    expect(hasContent([text("  \n "), BREAK])).toBe(false);
    expect(hasContent([{ kind: "code", text: " " }])).toBe(false);
  });

  test("looks inside bold, italic and links", () => {
    const wrapped = (...children: RichInline[]): RichInline[] => [
      {
        kind: "strong",
        children: [
          { kind: "emphasis", children: [{ kind: "link", url: "", children }] },
        ],
      },
    ];

    expect(hasContent(wrapped(text("Sodium")))).toBe(true);
    expect(hasContent(wrapped(text(" "), BREAK))).toBe(false);
    expect(hasContent(wrapped())).toBe(false);
  });
});

describe("trimmed", () => {
  test("drops the space and the line breaks around a line", () => {
    expect(
      trimmed([BREAK, text("  "), text("  Sodium "), BREAK, text(" "), BREAK]),
    ).toEqual([text("Sodium")]);
  });

  test("keeps one line break where several follow each other", () => {
    expect(trimmed([text("One"), BREAK, BREAK, BREAK, text("Two")])).toEqual([
      text("One"),
      BREAK,
      text("Two"),
    ]);
  });

  test("leaves what is not text or a break at the edges alone", () => {
    const code: RichInline = { kind: "code", text: " /reload " };

    expect(trimmed([code, text(" then "), PICTURE])).toEqual([
      code,
      text(" then "),
      PICTURE,
    ]);
  });

  test("is empty for a line of nothing", () => {
    expect(trimmed([text(" "), BREAK])).toEqual([]);
    expect(trimmed([])).toEqual([]);
  });
});
