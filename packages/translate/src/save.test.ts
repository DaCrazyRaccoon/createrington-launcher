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

const counted = (translation: string) => `
#: src/lib/saves.ts
msgid "{amount, plural, one {# hour played} other {# hours played}}"
msgstr "${translation}"
`;

test("writes the boxes of a counted text as braces, and leaves the file alone until they are whole", async () => {
  const source = await sourceOf(
    HEAD("en") +
      counted("{amount, plural, one {# hour played} other {# hours played}}"),
    HEAD("sk") + counted(""),
    "sk",
  );
  const [hours] = [...source.catalogue.keys()];
  const boxes = (forms: Record<string, string>) => ({
    [hours]: { by: "amount", parts: {}, sentence: { amount: forms } },
  });

  const half = await fileOf(source, boxes({ one: "# hodina" }));
  const whole = await fileOf(
    source,
    boxes({ one: "# hodina", few: "# hodiny", other: "# hodín" }),
  );
  const faulty = await fileOf(source, boxes({ other: "# hodín {navyse}" }));

  expect(half.text).toBe(source.file);
  expect(half).toMatchObject({ translated: 0, fresh: 0, leftOut: 0 });
  expect(whole.text).toBe(
    HEAD("sk") +
      counted(
        "{amount, plural, one {# hodina} few {# hodiny} other {# hodín}}",
      ),
  );
  expect(whole).toMatchObject({ translated: 1, fresh: 1, leftOut: 0 });
  expect(faulty.text).toBe(source.file);
  expect(faulty).toMatchObject({ translated: 0, leftOut: 1 });
});

test("keeps the translation of the build while the boxes written over it are not whole", async () => {
  const built = "{amount, plural, one {# hodina} other {# hodín}}";
  const source = await sourceOf(
    HEAD("en") +
      counted("{amount, plural, one {# hour played} other {# hours played}}"),
    HEAD("sk") + counted(built),
    "sk",
  );
  const [hours] = [...source.catalogue.keys()];
  const boxes = (by: string, forms: Record<string, string>) => ({
    [hours]: { by, parts: {}, sentence: { amount: forms } },
  });

  const halved = await fileOf(source, boxes("amount", { one: "# hodina" }));
  const switched = await fileOf(
    source,
    boxes("other", { one: "# hodina", other: "# hodín" }),
  );
  const retyped = await fileOf(
    source,
    boxes("amount", { one: "# hodina", other: "# hodiny" }),
  );

  expect(halved.text).toBe(source.file);
  expect(halved).toMatchObject({ translated: 1, fresh: 0, leftOut: 0 });
  expect(switched.text).toBe(source.file);
  expect(retyped.text).toBe(
    HEAD("sk") + counted("{amount, plural, one {# hodina} other {# hodiny}}"),
  );
  expect(retyped).toMatchObject({ translated: 1, fresh: 0, leftOut: 0 });
});

test("takes the translation of a counted text away when its boxes were all emptied", async () => {
  const source = await sourceOf(
    HEAD("en") +
      counted("{amount, plural, one {# hour played} other {# hours played}}"),
    HEAD("sk") + counted("{amount, plural, one {# hodina} other {# hodín}}"),
    "sk",
  );
  const [hours] = [...source.catalogue.keys()];

  const emptied = await fileOf(source, {
    [hours]: {
      by: "amount",
      parts: {},
      sentence: { amount: { one: "", other: "" } },
    },
  });

  expect(emptied.text).toBe(HEAD("sk") + counted(""));
  expect(emptied).toMatchObject({ translated: 0, fresh: 0, leftOut: 0 });
});
