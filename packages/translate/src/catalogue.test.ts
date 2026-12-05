import { expect, test } from "vitest";
import { formsOf, isCounted, shortOf, sourceOf } from "./catalogue";

const ENGLISH = `msgid ""
msgstr ""
"Language: en\\n"

#. placeholder {0}: files.length
#: src/lib/content-import.ts
msgid "{0, plural, one {# file} other {# files}}"
msgstr "{0, plural, one {# file} other {# files}}"

#. Under "Java will be reinstalled": Java is what is downloaded, later
#: src/pages/settings/components/troubleshooting-rows.tsx
msgid "Downloaded again when an instance needs it"
msgstr "Downloaded again when an instance needs it"

#: src/components/save-bar.tsx
#: src/pages/skins/components/skin-editor.tsx
msgid "Discard"
msgstr "Discard"
`;

const SLOVAK = `msgid ""
msgstr ""
"Language: sk\\n"

#: src/lib/content-import.ts
msgid "{0, plural, one {# file} other {# files}}"
msgstr ""

#: src/pages/settings/components/troubleshooting-rows.tsx
msgid "Downloaded again when an instance needs it"
msgstr "Stiahne sa znova, keď ju bude inštancia potrebovať"

#: src/components/save-bar.tsx
msgid "Discard"
msgstr "Zahodiť"
`;

test("reads each text with its note, its files and its translation", async () => {
  const { catalogue, file, language } = await sourceOf(ENGLISH, SLOVAK, "sk");
  const entries = [...catalogue.values()];

  expect(entries.map((entry) => entry.english)).toEqual([
    "{0, plural, one {# file} other {# files}}",
    "Downloaded again when an instance needs it",
    "Discard",
  ]);
  expect(entries[1]).toMatchObject({
    notes: [
      'Under "Java will be reinstalled": Java is what is downloaded, later',
    ],
    files: ["src/pages/settings/components/troubleshooting-rows.tsx"],
    translation: "Stiahne sa znova, keď ju bude inštancia potrebovať",
  });
  expect(entries[2].files).toEqual([
    "src/components/save-bar.tsx",
    "src/pages/skins/components/skin-editor.tsx",
  ]);
  expect(entries[0].translation).toBe("");
  expect(entries.every((entry) => catalogue.get(entry.id) === entry)).toBe(
    true,
  );
  expect(file).toBe(SLOVAK);
  expect(language).toBe("sk");
});

test("a text missing from the language's file is not translated", async () => {
  const { catalogue } = await sourceOf(ENGLISH, 'msgid ""\nmsgstr ""\n', "cs");

  expect([...catalogue.values()].map((entry) => entry.translation)).toEqual([
    "",
    "",
    "",
  ]);
});

test("shows a counted text by its forms", () => {
  const counted =
    "{0, plural, one {{done} of # file} other {{done} of # files}}";

  expect(isCounted(counted)).toBe(true);
  expect(isCounted("Download {version}")).toBe(false);
  expect(formsOf(counted)).toEqual(["{done} of # file", "{done} of # files"]);
  expect(shortOf(counted)).toBe("{done} of # files");
  expect(shortOf("Discard")).toBe("Discard");
});
