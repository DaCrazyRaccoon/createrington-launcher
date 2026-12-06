import { expect, test } from "vitest";
import { sourceOf } from "./catalogue";
import {
  fileRead,
  isRefused,
  languageOf,
  takingOf,
  type FileRead,
} from "./open";
import { fileOf } from "./save";
import { boxesOf, statusOf, typedOf, type Work } from "./work";

const HEAD = (code: string | null) => `msgid ""
msgstr ""
"POT-Creation-Date: 2026-12-01 23:03+0100\\n"
"Content-Type: text/plain; charset=utf-8\\n"
${code === null ? "" : `"Language: ${code}\\n"\n`}`;

const HOURS_ENGLISH =
  "{amount, plural, one {# hour played} other {# hours played}}";
const HOURS_SLOVAK =
  "{amount, plural, one {# hodina} few {# hodiny} other {# hodín}}";

const texts = (discard: string, download: string, hours = "") => `
#: src/components/save-bar.tsx
msgid "Discard"
msgstr "${discard}"

#: src/components/title-bar/update-button.tsx
msgid "Download {version}"
msgstr "${download}"

#: src/lib/saves.ts
msgid "${HOURS_ENGLISH}"
msgstr "${hours}"
`;

const ENGLISH =
  HEAD("en") + texts("Discard", "Download {version}", HOURS_ENGLISH);
const BUILD = HEAD("sk") + texts("Zahodiť", "");
const LANGUAGES = ["cs", "sk"];

async function built() {
  const source = await sourceOf(ENGLISH, BUILD, "sk");
  const idOf = (english: string) =>
    [...source.catalogue.values()].find((entry) => entry.english === english)
      ?.id ?? "";
  return {
    source,
    discard: idOf("Discard"),
    download: idOf("Download {version}"),
    hours: idOf(HOURS_ENGLISH),
  };
}

async function read(text: string, languages = LANGUAGES) {
  const all = await built();
  const file = await fileRead({ name: "sk.po", text }, all.source, languages);
  return { ...all, file };
}

async function taken(text: string, work: Work = {}) {
  const all = await read(text);
  if (isRefused(all.file)) throw new Error(all.file.reason);
  return { ...all, taking: takingOf(all.source.catalogue, work, all.file) };
}

test("reads the language a file names, without its region", () => {
  expect(languageOf(HEAD("sk"))).toBe("sk");
  expect(languageOf(HEAD("sk_SK").replace(/\n/g, "\r\n"))).toBe("sk");
  expect(languageOf(HEAD("pt-BR"))).toBe("pt");
  expect(languageOf(HEAD(null))).toBeNull();
  expect(languageOf(`${HEAD(null)}\nmsgid "Language: cs\\n"\n`)).toBeNull();
});

test("reads the translations of a file for the texts the build has", async () => {
  const { file, discard, download } = await read(
    `${HEAD("sk")}${texts("Zahodiť", "Stiahnuť {version}")}
msgid "A text the launcher had once"
msgstr "Aaa"

#~ msgid "A text the file gave up"
#~ msgstr "Bbb"
`,
  );

  expect(file).toEqual({
    name: "sk.po",
    texts: { [discard]: "Zahodiť", [download]: "Stiahnuť {version}" },
    held: 3,
    unknown: 1,
  });
});

test("refuses a file of another language and says how it is opened", async () => {
  const czech = HEAD("cs") + texts("Aaa", "");

  expect((await read(czech)).file).toEqual({
    name: "sk.po",
    reason: "This file is Czech. Switch to Czech to open it.",
  });
  expect((await read(czech, ["sk"])).file).toEqual({
    name: "sk.po",
    reason: "This file is Czech. This build has no Czech to translate.",
  });
});

test("takes a file that names no language as the one being translated", async () => {
  const { file, discard } = await read(HEAD(null) + texts("Aaa", ""));

  expect(file).toMatchObject({ texts: { [discard]: "Aaa" }, held: 1 });
});

test("refuses a file that holds no translation", async () => {
  const none = { name: "sk.po", reason: "It holds no translation." };

  expect((await read(HEAD("sk") + texts("", ""))).file).toEqual(none);
  expect((await read("not a translation")).file).toEqual(none);
});

test("takes what the file has differently from the build", async () => {
  const { taking, source, discard, download } = await taken(
    HEAD("sk") + texts("Zahodiť", "Stiahnuť {version}"),
  );

  expect(taking).toMatchObject({
    work: { [download]: "Stiahnuť {version}" },
    fresh: 1,
    replaced: 0,
    faulty: 0,
  });
  expect(taking.changed).toEqual([source.catalogue.get(download)]);
  expect(discard in taking.work).toBe(false);
});

test("the file's text takes the place of what was typed here", async () => {
  const { download } = await built();
  const { taking } = await taken(
    HEAD("sk") + texts("Zahodiť", "Stiahnuť {version}"),
    { [download]: "Aaa {version}" },
  );

  expect(taking).toMatchObject({
    work: { [download]: "Stiahnuť {version}" },
    fresh: 0,
    replaced: 1,
  });
});

test("a text the file leaves empty, or has as the build has it, changes nothing", async () => {
  const { discard, download } = await built();
  const typed = { [discard]: "Aaa", [download]: "Bbb {version}" };

  const { taking } = await taken(
    HEAD("sk") + texts("Zahodiť", "", HOURS_SLOVAK),
    typed,
  );

  expect(taking.work).toMatchObject(typed);
  expect(taking).toMatchObject({ fresh: 1, replaced: 0 });
});

test("a text typed here as the file has it is not counted", async () => {
  const { download } = await built();
  const typed = { [download]: "Stiahnuť {version}" };

  const { taking } = await taken(
    HEAD("sk") + texts("Zahodiť", "Stiahnuť {version}"),
    typed,
  );

  expect(taking).toEqual({
    work: typed,
    changed: [],
    fresh: 0,
    replaced: 0,
    faulty: 0,
  });
});

test("a text of the file with a problem comes in as one and stays out of a saved file", async () => {
  const { taking, source, download } = await taken(
    HEAD("sk") + texts("Zahodiť", "Stiahnuť"),
  );
  const entry = source.catalogue.get(download);

  expect(taking).toMatchObject({ fresh: 1, faulty: 1 });
  expect(entry && statusOf(entry, taking.work)).toBe("problem");
  expect(await fileOf(source, taking.work)).toMatchObject({
    text: BUILD,
    leftOut: 1,
  });
});

test("a counted text of the file opens in boxes and is written back as it came", async () => {
  const { taking, source, hours } = await taken(
    HEAD("sk") + texts("Zahodiť", "", HOURS_SLOVAK),
  );
  const entry = source.catalogue.get(hours);

  expect(entry && boxesOf(entry, taking.work)).toMatchObject({
    sentence: {
      amount: { one: "# hodina", few: "# hodiny", other: "# hodín" },
    },
  });
  expect(entry && typedOf(entry, taking.work)).toBe(HOURS_SLOVAK);
});

test("nothing of a file is taken twice", async () => {
  const text = HEAD("sk") + texts("Aaa", "Stiahnuť {version}", HOURS_SLOVAK);
  const first = await taken(text);

  const again = takingOf(
    first.source.catalogue,
    first.taking.work,
    first.file as FileRead,
  );

  expect(first.taking).toMatchObject({ fresh: 3 });
  expect(again).toMatchObject({ changed: [], fresh: 0, replaced: 0 });
});
