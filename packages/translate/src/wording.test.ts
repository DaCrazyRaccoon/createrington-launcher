import { expect, test } from "vitest";
import type { Entry } from "./catalogue";
import { faultsOf } from "./problems.mjs";
import { alikeLine, countedLabel, problemOf } from "./wording";

const problems = (english: string, typed: string) =>
  faultsOf(english, typed).map((fault) => problemOf(fault, "sk"));

test("says which value a translation lost, and why it matters", () => {
  expect(problems("Download {version}", "Stiahnuť")).toEqual([
    "{version} is missing. The launcher puts a value there, so the translation needs it too.",
  ]);
  expect(problems("v{version} · {channel}", "v")).toEqual([
    "{channel} and {version} are missing. The launcher puts a value there, so the translation needs it too.",
  ]);
});

test("says which value is not one of the text", () => {
  expect(problems("Download {version}", "Stiahnuť {verzia}")).toEqual([
    "{version} is missing. The launcher puts a value there, so the translation needs it too. {verzia} is not a value of this text.",
  ]);
});

test("words a brace without its pair, changed marks and an added address", () => {
  expect(problems("Download {version}", "Stiahnuť {version")).toEqual([
    "A brace opens or closes without its pair.",
  ]);
  expect(problems("Delete <0>{name}</0>", "Delete {name}")).toEqual([
    "The marks like <0> and </0> differ from the English.",
  ]);
  expect(problems("Open the page", "Open https://other.example")).toEqual([
    "The English has no such address: https://other.example. A translation adds none.",
  ]);
});

test("says which box of a counted text lost what it has to carry", () => {
  const box = { kind: "box" as const, missing: ["{size}"] };

  expect(problemOf({ ...box, part: null, form: "few" }, "sk")).toBe(
    "{size} is missing from the box for 2, 3, 4. The launcher puts something there, so the translation needs it too.",
  );
  expect(problemOf({ ...box, part: null, form: "=0" }, "sk")).toBe(
    "{size} is missing from the box for 0. The launcher puts something there, so the translation needs it too.",
  );
  expect(problemOf({ ...box, part: null, form: null }, "sk")).toBe(
    "{size} is missing from the sentence. The launcher puts something there, so the translation needs it too.",
  );
  expect(
    problemOf(
      { kind: "box", part: "worlds", form: "other", missing: ["<0>", "</0>"] },
      "sk",
    ),
  ).toBe(
    "<0> and </0> are missing from the words for {worlds}, the box for 0, 5, 6 …. The launcher puts something there, so the translation needs it too.",
  );
});

const named = (context: string | null): Entry => ({
  id: context ?? "plain",
  english: "All",
  context,
  notes: [],
  files: [],
  translation: "",
});

test("names the other texts that read the same when each has a name", () => {
  expect(
    alikeLine([named("Content kinds tab"), named("Instances filter")], false),
  ).toBe(
    "Reads the same in English as 2 other texts: Content kinds tab, Instances filter.",
  );
  expect(alikeLine([named("Servers tab")], true)).toBe(
    "Reads the same in English as 1 other text: Servers tab. The launcher cannot tell which one it shows, so all are listed until their translations differ.",
  );
});

test("counts the other texts that read the same when one has no name", () => {
  expect(alikeLine([named(null)], false)).toBe(
    "Reads the same in English as 1 other text.",
  );
  expect(alikeLine([named(null), named("Sort order")], false)).toBe(
    "Reads the same in English as 2 other texts.",
  );
});

test("words a count for one and for any other number", () => {
  expect(countedLabel(1, "translation", "translations")).toBe("1 translation");
  expect(countedLabel(0, "translation", "translations")).toBe("0 translations");
  expect(countedLabel(1192, "is new here.", "are new here.")).toBe(
    "1,192 are new here.",
  );
});
