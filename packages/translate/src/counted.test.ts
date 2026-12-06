import { expect, test } from "vitest";
import {
  blankOf,
  countedOf,
  countersOf,
  englishLines,
  faultsOfCounted,
  formsIn,
  isEmpty,
  isWhole,
  madeFor,
  neededIn,
  partsOf,
  previewOf,
  sampleOf,
  shapeOf,
  shortOf,
  triesOf,
  withBox,
  writtenOf,
  type Counted,
  type Counting,
  type Shape,
} from "./counted";
import { numberFormsOf } from "./numbers";
import type { Values } from "./probe/record";

const HOURS = "{amount, plural, one {# hour played} other {# hours played}}";
const WORLDS = "{count, plural, =0 {No worlds} one {# world} other {# worlds}}";
const TO_DOWNLOAD =
  "{fileCount, plural, one {# file, {size} to download} other {# files, {size} to download}}";
const IMPORTED =
  "{files, plural, one {{added} of # file will be imported} other {{added} of # files will be imported}}";
const PACKS =
  "{resourcePacks, plural, one {# resource pack} other {# resource packs}}, {shaders, plural, one {# shader} other {# shaders}}";
const BACKED_UP =
  "{worlds, plural, one {# world of {modpack} was backed up} other {# worlds of {modpack} were backed up}}, {failed, plural, one {# world was not} other {# worlds were not}}. {problem}";
const REQUIRE =
  "<0>{more, plural, one {{first} and # more} other {{first} and # more}}</0> require it.";
const IMPORTED_SK =
  "{added, plural, one {# z {files, plural, one {# súboru} other {# súborov}} bude importovaný} few {# z {files, plural, one {# súboru} other {# súborov}} budú importované} other {# z {files, plural, one {# súboru} other {# súborov}} bude importovaných}}";

function shaped(english: string): Shape {
  const shape = shapeOf(english);
  if (!shape) throw new Error(`not counted: ${english}`);
  return shape;
}

function counting(
  english: string,
  model: Counted | null = null,
  screen: Values[] = [],
): Counting {
  const shape = shaped(english);
  return {
    english,
    shape,
    model: model ?? blankOf(shape),
    language: "sk",
    screen,
  };
}

const [ONE, FEW, OTHER] = numberFormsOf("sk");
const SK_HOURS: Counted = {
  by: "amount",
  parts: {},
  sentence: {
    amount: {
      one: "# hodina",
      few: "# hodiny",
      other: "# hodín",
    },
  },
};
const SK_IMPORTED = countedOf(IMPORTED_SK) as Counted;

test("reads a text that counts by one number as a sentence with a box per form", () => {
  expect(countedOf(HOURS)).toEqual({
    by: "amount",
    parts: {},
    sentence: { amount: { one: "# hour played", other: "# hours played" } },
  });
  expect(shaped(WORLDS)).toMatchObject({ numbers: ["count"], exact: ["=0"] });
});

test("reads two counted things side by side as words for each and one sentence", () => {
  expect(countedOf(BACKED_UP)).toEqual({
    by: null,
    parts: {
      worlds: {
        one: "# world of {modpack} was backed up",
        other: "# worlds of {modpack} were backed up",
      },
      failed: { one: "# world was not", other: "# worlds were not" },
    },
    sentence: { "": { other: "{worlds}, {failed}. {problem}" } },
  });
  expect(shaped(BACKED_UP).numbers).toEqual(["worlds", "failed"]);
});

test("reads the words around a counted part into every form of the sentence", () => {
  expect(countedOf(REQUIRE)?.sentence.more).toEqual({
    one: "<0>{first} and # more</0> require it.",
    other: "<0>{first} and # more</0> require it.",
  });
});

test("reads a number counted inside the sentence as words of its own", () => {
  expect(SK_IMPORTED).toEqual({
    by: "added",
    parts: { files: { one: "# súboru", other: "# súborov" } },
    sentence: {
      added: {
        one: "# z {files} bude importovaný",
        few: "# z {files} budú importované",
        other: "# z {files} bude importovaných",
      },
    },
  });
});

test("does not read what the boxes cannot hold", () => {
  expect(countedOf("Download {version}")).toBeNull();
  expect(countedOf("{count, plural, one {# file")).toBeNull();
  expect(countedOf("{count, plural, offset:1 other {# more}}")).toBeNull();
  expect(
    countedOf("{who, select, you {You} other {{count, plural, other {#}}}}"),
  ).toBeNull();
  expect(
    countedOf(
      "{a, plural, other {{b, plural, other {{c, plural, other {#}}}}}}",
    ),
  ).toBeNull();
  expect(
    countedOf(
      "{a, plural, one {{b, plural, other {x}}} other {{b, plural, other {y}}}}",
    ),
  ).toBeNull();
});

test("writes the boxes back as the braces they were read from", () => {
  for (const english of [
    HOURS,
    WORLDS,
    TO_DOWNLOAD,
    IMPORTED,
    PACKS,
    BACKED_UP,
  ]) {
    expect(writtenOf(shaped(english), shaped(english).english)).toBe(english);
  }
  expect(writtenOf(shaped(IMPORTED), SK_IMPORTED)).toBe(IMPORTED_SK);
  expect(writtenOf(shaped(REQUIRE), shaped(REQUIRE).english)).toBe(
    "{more, plural, one {<0>{first} and # more</0> require it.} other {<0>{first} and # more</0> require it.}}",
  );
});

test("keeps a brace and a number sign that are words, not marks", () => {
  const quoted = "{count, plural, one {'{'#'}' is '#'1} other {# l'été}}";
  const model = countedOf(quoted);

  expect(model?.sentence.count).toEqual({
    one: "'{'#'}' is '#'1",
    other: "# l'été",
  });
  expect(countedOf(writtenOf(shaped(quoted), model as Counted))).toEqual(model);
});

test("keeps an apostrophe that stands right before a value or the number", () => {
  const elided =
    "{count, plural, one {l''{name} et l''{other}} other {d''# x'''{'}}";
  const joined = "l''{a, plural, other {#}} et {b, plural, other {''# it's}}";

  expect(countedOf(elided)?.sentence.count).toEqual({
    one: "l''{name} et l''{other}",
    other: "d''# x'''{'",
  });
  expect(writtenOf(shaped(elided), countedOf(elided) as Counted)).toBe(elided);
  expect(writtenOf(shaped(joined), countedOf(joined) as Counted)).toBe(joined);
});

test("a text is whole when the last box of every group is filled, and an empty box is left out", () => {
  const shape = shaped(HOURS);
  const one = withBox(blankOf(shape), null, "one", "# hodina");
  const whole = withBox(one, null, "other", "# hodín");

  expect(isWhole(shape, one)).toBe(false);
  expect(writtenOf(shape, one)).toBe("");
  expect(isWhole(shape, whole)).toBe(true);
  expect(writtenOf(shape, withBox(whole, null, "few", ""))).toBe(
    "{amount, plural, one {# hodina} other {# hodín}}",
  );
});

test("a number the sentence stops changing with gets words of its own", () => {
  const shape = shaped(IMPORTED);
  const english = blankOf(shape);
  const switched = { ...english, by: "added" };

  expect(partsOf(shape, english)).toEqual([]);
  expect(partsOf(shape, switched)).toEqual(["files"]);
  expect(neededIn(shape, english, null)).toEqual(["{added}"]);
  expect(neededIn(shape, switched, null)).toEqual(["{files}"]);
  expect(isWhole(shape, withBox(switched, null, "other", "# z {files}"))).toBe(
    false,
  );
});

test("keeps the boxes of each number the sentence changed with", () => {
  const shape = shaped(IMPORTED);
  const typed = withBox(blankOf(shape), null, "other", "{added} z # súborov");
  const there = withBox(
    { ...typed, by: "added" },
    null,
    "other",
    "# z {files}",
  );

  expect(writtenOf(shape, { ...there, by: "files" })).toBe(
    "{files, plural, other {{added} z # súborov}}",
  );
});

test("names what a box of the sentence and a box of words have to carry", () => {
  const shape = shaped(BACKED_UP);

  expect(neededIn(shape, shape.english, null)).toEqual([
    "{worlds}",
    "{failed}",
    "{problem}",
  ]);
  expect(neededIn(shape, shape.english, "worlds")).toEqual(["{modpack}"]);
  expect(neededIn(shape, shape.english, "failed")).toEqual([]);
  expect(neededIn(shaped(REQUIRE), shaped(REQUIRE).english, null)).toEqual([
    "{first}",
    "<0>",
    "</0>",
  ]);
});

test("finds the box that lost what it has to carry", () => {
  const shape = shaped(TO_DOWNLOAD);
  const lost = withBox(
    withBox(blankOf(shape), null, "few", "# súbory"),
    null,
    "other",
    "# súborov, {size}",
  );

  expect(faultsOfCounted(TO_DOWNLOAD, shape, lost)).toEqual([
    { kind: "box", part: null, form: "few", missing: ["{size}"] },
  ]);
  expect(faultsOfCounted(TO_DOWNLOAD, shape, shape.english)).toEqual([]);
  expect(faultsOfCounted(IMPORTED, shaped(IMPORTED), SK_IMPORTED)).toEqual([]);
});

test("finds what the check of the file finds in the braces the boxes make", () => {
  const shape = shaped(HOURS);
  const typed = (text: string) => withBox(blankOf(shape), null, "other", text);

  expect(faultsOfCounted(HOURS, shape, typed("# hodín {navyse}"))).toEqual([
    { kind: "values", wanted: ["amount"], given: ["amount", "navyse"] },
  ]);
  expect(faultsOfCounted(HOURS, shape, typed("# hodín {navyse"))[0].kind).toBe(
    "braces",
  );
  expect(faultsOfCounted(HOURS, shape, blankOf(shape))).toEqual([]);
});

test("names the one box of a sentence that changes with nothing", () => {
  const shape = shaped(PACKS);
  const joined = withBox(shape.english, null, "other", "{resourcePacks}");

  expect(faultsOfCounted(PACKS, shape, joined)).toEqual([
    { kind: "box", part: null, form: null, missing: ["{shaders}"] },
  ]);
});

test("a group of boxes has the forms of the language, and the sentence that changes with nothing one box", () => {
  const keys = (english: string, part: string | null) =>
    formsIn(counting(english), part).map(({ key }) => key);

  expect(keys(HOURS, null)).toEqual(["one", "few", "other"]);
  expect(keys(WORLDS, null)).toEqual(["=0", "one", "few", "other"]);
  expect(keys(PACKS, "shaders")).toEqual(["one", "few", "other"]);
  expect(keys(PACKS, null)).toEqual(["other"]);
});

test("says what a box makes with a number of its form, one from the screen when there is one", () => {
  const counted = counting(HOURS, SK_HOURS, [{ amount: 12 }, { amount: 1 }]);

  expect(previewOf(counted, null, ONE)).toEqual({
    kind: "makes",
    text: "1 hodina",
    seen: true,
  });
  expect(previewOf(counted, null, FEW)).toEqual({
    kind: "makes",
    text: "3 hodiny",
    seen: false,
  });
  expect(previewOf(counted, null, OTHER)).toEqual({
    kind: "makes",
    text: "12 hodín",
    seen: true,
  });
});

test("shows an apostrophe the file writes twice once in what a box makes", () => {
  const typed = withBox(blankOf(shaped(HOURS)), null, "other", "x''# y'z");

  expect(previewOf(counting(HOURS, typed), null, OTHER)).toEqual({
    kind: "makes",
    text: "x'5 y'z",
    seen: false,
  });
  expect(sampleOf(counting(HOURS, typed, [{ amount: 12 }]))).toBe("x'12 y'z");
});

test("holds nothing once every box is empty, the boxes of another number included", () => {
  const blank = blankOf(shaped(IMPORTED));
  const typed = withBox(blank, null, "other", "# z");

  expect(isEmpty(blank)).toBe(true);
  expect(isEmpty(typed)).toBe(false);
  expect(isEmpty(withBox(typed, null, "other", ""))).toBe(true);
  expect(isEmpty({ ...typed, by: "added" })).toBe(false);
});

test("says that an empty box uses the last one, and that the text stays English until then", () => {
  const shape = shaped(HOURS);
  const last = withBox(blankOf(shape), null, "other", "# hodín");

  expect(previewOf(counting(HOURS, last), null, FEW)).toEqual({
    kind: "last",
    text: "3 hodín",
  });
  expect(previewOf(counting(HOURS), null, FEW)).toEqual({
    kind: "english",
    text: "3 hours played",
  });
  expect(previewOf(counting(PACKS), "shaders", FEW)).toBeNull();
});

test("fills a number's own words and the launcher's values into what a box makes", () => {
  const counted = counting(IMPORTED, SK_IMPORTED, [{ added: 3, files: 5 }]);

  expect(previewOf(counted, null, FEW)).toEqual({
    kind: "makes",
    text: "3 z 5 súborov budú importované",
    seen: true,
  });
  expect(
    previewOf(
      counting(IMPORTED, SK_IMPORTED, [{ added: 0, files: 2 }]),
      null,
      FEW,
    ),
  ).toEqual({
    kind: "makes",
    text: "3 z 5 súborov budú importované",
    seen: false,
  });
  expect(previewOf(counted, null, ONE)).toEqual({
    kind: "makes",
    text: "1 z 5 súborov bude importovaný",
    seen: false,
  });
  expect(previewOf(counted, "files", ONE)).toEqual({
    kind: "makes",
    text: "1 súboru",
    seen: false,
  });
  expect(
    previewOf(
      counting(TO_DOWNLOAD, shaped(TO_DOWNLOAD).english, [
        { fileCount: 7, size: "18 MB" },
      ]),
      null,
      OTHER,
    ),
  ).toEqual({ kind: "makes", text: "7 files, 18 MB to download", seen: true });
});

test("shows a number whose words are not typed yet as the number alone", () => {
  const shape = shaped(IMPORTED);
  const model = withBox(
    { ...blankOf(shape), by: "added" },
    null,
    "other",
    "# z {files}",
  );

  expect(previewOf(counting(IMPORTED, model), null, OTHER)).toEqual({
    kind: "makes",
    text: "5 z 5 …",
    seen: false,
  });
});

test("lists what a text with two numbers makes for a few of them, the ones on screen first", () => {
  const counted = counting(IMPORTED, SK_IMPORTED, [{ added: 2, files: 9 }]);

  expect(triesOf(counted)).toEqual([
    { label: "2, 9", made: "2 z 9 súborov budú importované" },
    { label: "1, 1", made: "1 z 1 súboru bude importovaný" },
    { label: "1, 5", made: "1 z 5 súborov bude importovaný" },
    { label: "3, 5", made: "3 z 5 súborov budú importované" },
  ]);
  expect(triesOf(counting(HOURS, SK_HOURS))).toEqual([]);
  expect(triesOf(counting(PACKS)).map(({ label }) => label)).toEqual([
    "1, 1",
    "1, 5",
    "3, 5",
    "5, 5",
  ]);
});

test("makes the English while the text is not whole", () => {
  expect(madeFor(counting(PACKS), { resourcePacks: 1, shaders: 3 })).toBe(
    "1 resource pack, 3 shaders",
  );
});

test("offers the sentence every number the launcher gives the text", () => {
  const seen = [{ added: 3, files: 5 }];

  expect(countersOf(counting(IMPORTED, null, seen))).toEqual([
    "files",
    "added",
  ]);
  expect(countersOf(counting(IMPORTED, SK_IMPORTED, [{ files: 5 }]))).toEqual([
    "files",
    "added",
  ]);
  expect(
    countersOf(counting(TO_DOWNLOAD, null, [{ fileCount: 2, size: "18 MB" }])),
  ).toEqual(["fileCount"]);
  expect(
    countersOf(counting(PACKS, null, [{ resourcePacks: 1, shaders: 2 }])),
  ).toEqual([]);
});

test("offers the sentence every value of a text the launcher does not show", () => {
  expect(countersOf(counting(IMPORTED))).toEqual(["files", "added"]);
  expect(countersOf(counting(TO_DOWNLOAD))).toEqual(["fileCount", "size"]);
  expect(countersOf(counting(HOURS))).toEqual(["amount"]);
  expect(countersOf(counting(PACKS))).toEqual([]);
});

test("shows the English as the launcher draws it, for one and for several", () => {
  expect(englishLines(HOURS, shaped(HOURS), [])).toEqual([
    "1 hour played",
    "5 hours played",
  ]);
  expect(englishLines(WORLDS, shaped(WORLDS), [])).toEqual([
    "No worlds",
    "1 world",
    "5 worlds",
  ]);
  expect(
    englishLines(IMPORTED, shaped(IMPORTED), [{ added: 3, files: 5 }]),
  ).toEqual(["1 of 1 file will be imported", "3 of 5 files will be imported"]);
  expect(englishLines(TO_DOWNLOAD, shaped(TO_DOWNLOAD), [])).toEqual([
    "1 file, {size} to download",
    "5 files, {size} to download",
  ]);
});

test("shows what the whole text makes with what the launcher shows of it", () => {
  expect(
    sampleOf(counting(IMPORTED, SK_IMPORTED, [{ added: 0, files: 2 }])),
  ).toBe("0 z 2 súborov bude importovaných");
  expect(sampleOf(counting(IMPORTED, SK_IMPORTED))).toBe(
    "5 z 5 súborov bude importovaných",
  );
});

test("shows a counted text in one line", () => {
  expect(shortOf(shaped(PACKS), shaped(PACKS).english)).toBe(
    "# resource packs, # shaders",
  );
  expect(shortOf(shaped(IMPORTED), SK_IMPORTED)).toBe(
    "# z # súborov bude importovaných",
  );
});
