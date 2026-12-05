import { expect, test } from "vitest";
import { sourceOf } from "./catalogue";
import { fileOf } from "./save";

const HEAD = (code: string) => `msgid ""
msgstr ""
"POT-Creation-Date: 2026-12-01 23:03+0100\\n"
"MIME-Version: 1.0\\n"
"Content-Type: text/plain; charset=utf-8\\n"
"Content-Transfer-Encoding: 8bit\\n"
"X-Generator: @lingui/cli\\n"
"Language: ${code}\\n"
`;

const texts = (discard: string, download: string) => `
#: src/components/save-bar.tsx
#: src/pages/skins/components/skin-editor.tsx
msgid "Discard"
msgstr "${discard}"

#. The version of the launcher that can be downloaded
#: src/components/title-bar/update-button.tsx
msgid "Download {version}"
msgstr "${download}"

#: src/pages/settings/settings-dialog.tsx
msgctxt "Heading"
msgid "Reset"
msgstr ""
`;

const ENGLISH = HEAD("en") + texts("Discard", "Download {version}");
const SLOVAK = HEAD("sk") + texts("Zahodiť", "");

async function opened() {
  const source = await sourceOf(ENGLISH, SLOVAK, "sk");
  const idOf = (english: string) =>
    [...source.catalogue.values()].find((entry) => entry.english === english)
      ?.id ?? "";
  return {
    source,
    discard: idOf("Discard"),
    download: idOf("Download {version}"),
  };
}

test("writes the file of the build back as it is when nothing was typed", async () => {
  const { source } = await opened();

  expect(await fileOf(source, {})).toEqual({
    name: "sk.po",
    text: SLOVAK,
    translated: 1,
    fresh: 0,
    leftOut: 0,
  });
});

test("writes what was typed where the file has the text, and nothing else differs", async () => {
  const { source, download } = await opened();

  const file = await fileOf(source, { [download]: "Stiahnuť {version}" });

  expect(file.text).toBe(HEAD("sk") + texts("Zahodiť", "Stiahnuť {version}"));
  expect(file).toMatchObject({ translated: 2, fresh: 1, leftOut: 0 });
});

test("leaves a text with a problem as the build has it, and counts it", async () => {
  const { source, download, discard } = await opened();

  const file = await fileOf(source, {
    [download]: "Stiahnuť",
    [discard]: "Zahodiť {version}",
  });

  expect(file.text).toBe(SLOVAK);
  expect(file).toMatchObject({ translated: 1, fresh: 0, leftOut: 2 });
});

test("takes a translation away and skips a text the build does not have", async () => {
  const { source, discard } = await opened();

  const file = await fileOf(source, { [discard]: "", gone: "Nothing" });

  expect(file.text).toBe(HEAD("sk") + texts("", ""));
  expect(file).toMatchObject({ translated: 0, fresh: 0, leftOut: 0 });
});
