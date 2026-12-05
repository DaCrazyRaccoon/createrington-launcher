import { expect, test } from "vitest";
import { faultsOf } from "./problems.mjs";
import { problemOf } from "./wording";

const problems = (english: string, typed: string) =>
  faultsOf(english, typed).map(problemOf);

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
  expect(problems("Download {version}", "Stiahnuť {version")[0]).toMatch(
    /^A brace opens or closes without its pair\./,
  );
  expect(problems("Delete <0>{name}</0>", "Delete {name}")[0]).toMatch(
    /^The marks like <0> and <\/0> differ from the English\./,
  );
  expect(problems("Open the page", "Open https://other.example")).toEqual([
    "The English has no such address: https://other.example. A translation adds none.",
  ]);
});
