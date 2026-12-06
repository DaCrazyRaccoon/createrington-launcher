import { expect, test } from "vitest";
import type { Catalogue, Entry } from "./catalogue";
import { madeOf } from "./made";
import {
  boxesOf,
  changedIn,
  faultsIn,
  isHalfWritten,
  isLeftToDo,
  messagesOf,
  shownOf,
  statusOf,
  translatedIn,
  typedOf,
  withTyped,
} from "./work";

const entry = (id: string, english: string, translation = ""): Entry => ({
  id,
  english,
  context: null,
  notes: [],
  files: [],
  translation,
});

const DOWNLOAD = entry("download", "Download {version}");
const DISCARD = entry("discard", "Discard", "Zahodiť");
const SENTENCE = entry("sentence", "Delete <0>{name}</0>");
const HOURS = entry(
  "hours",
  "{amount, plural, one {# hour played} other {# hours played}}",
);
const CATALOGUE: Catalogue = new Map(
  [DOWNLOAD, DISCARD, SENTENCE, HOURS].map((one) => [one.id, one]),
);

test("a text is what was typed, else what the build has", () => {
  expect(typedOf(DISCARD, {})).toBe("Zahodiť");
  expect(typedOf(DISCARD, { discard: "" })).toBe("");
  expect(typedOf(DOWNLOAD, { download: "Stiahnuť {version}" })).toBe(
    "Stiahnuť {version}",
  );
});

test("says how far a text is", () => {
  expect(statusOf(DOWNLOAD, {})).toBe("none");
  expect(statusOf(DISCARD, {})).toBe("done");
  expect(statusOf(DOWNLOAD, { download: "Stiahnuť {version}" })).toBe("yours");
  expect(statusOf(DOWNLOAD, { download: "Stiahnuť" })).toBe("problem");
  expect(statusOf(DISCARD, { discard: "" })).toBe("none");
  expect(isLeftToDo(DOWNLOAD, { download: "Stiahnuť" })).toBe(true);
  expect(isLeftToDo(DOWNLOAD, { download: "Stiahnuť {version}" })).toBe(false);
});

test("names what is wrong with a typed text, and nothing for an empty one", () => {
  expect(faultsIn(DOWNLOAD, { download: "Stiahnuť" })).toEqual([
    { kind: "values", wanted: ["version"], given: [] },
  ]);
  expect(faultsIn(DOWNLOAD, {})).toEqual([]);
});

test("keeps only what differs from the build", () => {
  const typed = withTyped({}, DISCARD, "Stiahnuť");
  expect(typed).toEqual({ discard: "Stiahnuť" });
  expect(withTyped(typed, DISCARD, "Zahodiť")).toEqual({});
  expect(withTyped({}, DISCARD, "")).toEqual({ discard: "" });
  expect(withTyped({ other: "x" }, DOWNLOAD, "")).toEqual({ other: "x" });
});

test("counts what is changed and what is translated", () => {
  const work = {
    download: "Stiahnuť {version}",
    sentence: "Delete {name}",
    discard: "",
    gone: "A text this build no longer has",
  };

  expect(changedIn(CATALOGUE, work).map(({ id }) => id)).toEqual([
    "download",
    "sentence",
    "discard",
  ]);
  expect(translatedIn(CATALOGUE, {})).toBe(1);
  expect(translatedIn(CATALOGUE, work)).toBe(1);
  expect(translatedIn(CATALOGUE, { download: "Stiahnuť {version}" })).toBe(2);
});

const WHOLE = {
  by: "amount",
  parts: {},
  sentence: {
    amount: { one: "# hodina", few: "# hodiny", other: "# hodín" },
  },
};
const HALF = { ...WHOLE, sentence: { amount: { one: "# hodina" } } };
const WRITTEN =
  "{amount, plural, one {# hodina} few {# hodiny} other {# hodín}}";

test("reads a counted text as boxes: the ones typed, else the message, else empty ones", () => {
  expect(boxesOf(DOWNLOAD, {})).toBeNull();
  expect(boxesOf(HOURS, {})).toEqual({ by: "amount", parts: {}, sentence: {} });
  expect(boxesOf(HOURS, { hours: HALF })).toBe(HALF);
  expect(boxesOf({ ...HOURS, translation: WRITTEN }, {})).toEqual(WHOLE);
  expect(boxesOf(HOURS, { hours: "{amount} hodín" })).toBeNull();
});

test("the message of a counted text is the braces its boxes make, and nothing until they are whole", () => {
  expect(typedOf(HOURS, { hours: WHOLE })).toBe(WRITTEN);
  expect(typedOf(HOURS, { hours: HALF })).toBe("");
  expect(statusOf(HOURS, { hours: WHOLE })).toBe("yours");
  expect(statusOf(HOURS, { hours: HALF })).toBe("none");
  expect(statusOf({ ...HOURS, translation: WRITTEN }, { hours: WHOLE })).toBe(
    "done",
  );
  expect(shownOf(HOURS, { hours: HALF })).toBe(HOURS.english);
  expect(messagesOf([HOURS], { hours: WHOLE })).toEqual(
    messagesOf([HOURS], { hours: WRITTEN }),
  );
});

test("a box that lost a value is a problem before the text is whole", () => {
  const lost = {
    by: "files",
    parts: {},
    sentence: { files: { one: "# súbor" } },
  };
  const done = entry(
    "done",
    "{files, plural, one {{done} of # file} other {{done} of # files}}",
  );

  expect(faultsIn(done, { done: lost })).toEqual([
    { kind: "box", part: null, form: "one", missing: ["{done}"] },
  ]);
  expect(statusOf(done, { done: lost })).toBe("problem");
  expect(isLeftToDo(done, { done: lost })).toBe(true);
});

test("the launcher draws what is typed, and the English while that cannot be drawn", () => {
  expect(shownOf(DOWNLOAD, {})).toBe("Download {version}");
  expect(shownOf(DOWNLOAD, { download: "Stiahnuť" })).toBe("Stiahnuť");
  expect(shownOf(DOWNLOAD, { download: "Stiahnuť {version" })).toBe(
    "Download {version}",
  );
  expect(shownOf(SENTENCE, { sentence: "Delete <0>{name}" })).toBe(
    "Delete <0>{name}</0>",
  );
  expect(shownOf(DISCARD, { discard: "" })).toBe("Discard");
});

test("compiles the messages the launcher loads", () => {
  expect(
    messagesOf([DOWNLOAD, DISCARD], { download: "Stiahnuť {version}" }),
  ).toEqual({
    download: ["Stiahnuť ", ["version"]],
    discard: ["Zahodiť"],
  });
});

test("says what a typed text makes with the launcher's values", () => {
  expect(madeOf("Stiahnuť {version}", "sk", { version: "0.5.9" })).toBe(
    "Stiahnuť 0.5.9",
  );
  expect(madeOf("Delete <0>{name}</0>", "sk", { name: "old.jar" })).toBe(
    "Delete old.jar",
  );
  expect(madeOf("Stiahnuť {version", "sk", { version: "0.5.9" })).toBeNull();
});

test("boxes that were all emptied take the translation of the build away", () => {
  const built = { ...HOURS, translation: WRITTEN };
  const emptied = {
    by: "amount",
    parts: {},
    sentence: { amount: { one: "", few: "", other: "" } },
  };
  const work = withTyped({}, built, emptied);

  expect(work).toEqual({ hours: emptied });
  expect(typedOf(built, work)).toBe("");
  expect(statusOf(built, work)).toBe("none");
  expect(isHalfWritten(built, work)).toBe(false);
  expect(isHalfWritten(built, { hours: HALF })).toBe(true);
  expect(shownOf(built, work)).toBe(HOURS.english);
  expect(changedIn(new Map([["hours", built]]), work)).toEqual([built]);
});

test("keeps no boxes that say no more than the build does", () => {
  const emptied = {
    by: "amount",
    parts: {},
    sentence: { amount: { one: "" } },
  };
  const switched = { ...emptied, by: "other" };

  expect(withTyped({ hours: HALF }, HOURS, emptied)).toEqual({});
  expect(withTyped({}, HOURS, switched)).toEqual({ hours: switched });
  expect(withTyped({}, HOURS, HALF)).toEqual({ hours: HALF });
  expect(withTyped({}, { ...HOURS, translation: WRITTEN }, WHOLE)).toEqual({});
});
