import { expect, test } from "vitest";
import type { Catalogue, Entry } from "../catalogue";
import { countedOf, type Counted } from "../counted";
import { EVERYTHING, listedIn, nextIn, wordsIn } from "./listing";

const entry = (id: string, english: string, translation = ""): Entry => ({
  id,
  english,
  context: null,
  notes: [],
  files: [],
  translation,
});

const HOURS = "{amount, plural, one {# hour played} other {# hours played}}";
const SK_HOURS =
  "{amount, plural, one {# hodina} few {# hodiny} other {# hodín}}";
const CATALOGUE: Catalogue = new Map(
  [
    entry("png", ".png file", "Súbor .png"),
    entry("hours", HOURS),
    entry("download", "Download {version}"),
    entry("failed", "Download failed", "Stiahnutie zlyhalo"),
    entry("discard", "Discard"),
  ].map((one) => [one.id, one]),
);

const idsOf = (entries: readonly Entry[]) => entries.map(({ id }) => id);
const listed = (
  listing: Partial<typeof EVERYTHING>,
  work = {},
  open: string | null = null,
) => idsOf(listedIn(CATALOGUE, work, { ...EVERYTHING, ...listing }, open));

test("lists every text in the order of the file", () => {
  expect(listed({})).toEqual(["png", "hours", "download", "failed", "discard"]);
});

test("finds a text by its English or its translation, in any case", () => {
  expect(listed({ query: " download " })).toEqual(["download", "failed"]);
  expect(listed({ query: "STIAHNUTIE" })).toEqual(["failed"]);
  expect(listed({ query: "stiahnuť" }, { download: "Stiahnuť" })).toEqual([
    "download",
  ]);
  expect(listed({ query: "nothing like it" })).toEqual([]);
});

test("searches the words of a counted text, not its braces", () => {
  expect(wordsIn(HOURS)).toBe("# hour played # hours played");
  expect(wordsIn("Download {version}")).toBe("Download {version}");
  expect(listed({ query: "one" })).toEqual([]);
  expect(listed({ query: "plural" })).toEqual([]);
  expect(listed({ query: "hodiny" }, { hours: SK_HOURS })).toEqual(["hours"]);
  expect(
    listed({ query: "hodiny" }, { hours: countedOf(SK_HOURS) as Counted }),
  ).toEqual(["hours"]);
});

test("finds an apostrophe the file writes twice by typing it once", () => {
  expect(wordsIn("''{version}' isn't")).toBe("'{version}' isn't");
  expect(
    listed({ query: "'{version}'" }, { download: "''{version}''" }),
  ).toEqual(["download"]);
});

test("narrows the list to what is left, what was changed here, a problem, or the counted texts", () => {
  const work = { download: "Stiahnuť", discard: "Zahodiť", failed: "" };

  expect(listed({ filter: "todo" }, work)).toEqual([
    "hours",
    "download",
    "failed",
  ]);
  expect(listed({ filter: "changed" }, work)).toEqual([
    "download",
    "failed",
    "discard",
  ]);
  expect(listed({ filter: "problem" }, work)).toEqual(["download"]);
  expect(listed({ filter: "counted" }, work)).toEqual(["hours"]);
  expect(listed({ filter: "todo", query: "hour" }, work)).toEqual(["hours"]);
});

test("keeps the open text in the list whatever the search and the filter say", () => {
  expect(listed({ query: "download" }, {}, "png")).toEqual([
    "png",
    "download",
    "failed",
  ]);
  expect(listed({ filter: "counted" }, {}, "discard")).toEqual([
    "hours",
    "discard",
  ]);
});

test("goes to the next text that is not translated, round the end of the list", () => {
  const ids = ["a", "b", "c", "d"];
  const untranslated = (id: string) => id === "a" || id === "d";

  expect(nextIn(ids, "a", untranslated)).toBe("d");
  expect(nextIn(ids, "d", untranslated)).toBe("a");
  expect(nextIn(ids, "b", () => false)).toBe("c");
  expect(nextIn(ids, "d", () => false)).toBe("a");
  expect(nextIn(["a"], "a", untranslated)).toBe("a");
  expect(nextIn(ids, "gone", untranslated)).toBe("a");
});
