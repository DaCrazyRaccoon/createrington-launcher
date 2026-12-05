import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { isCounted, readPo } from "../packages/translate/src/catalogue.ts";
import {
  countedOf,
  shapeOf,
  writtenOf,
} from "../packages/translate/src/counted.ts";

const FOLDER = new URL("../src/locales/", import.meta.url);

async function messagesOf(file) {
  const locale = file.replace(".po", "");
  const catalogue = await readPo(
    readFileSync(new URL(file, FOLDER), "utf8"),
    locale,
  );
  return Object.values(catalogue).filter((message) => !message.obsolete);
}

test("the boxes of the translate window hold every counted text of the catalogue", async () => {
  const counted = (await messagesOf("en.po"))
    .map((message) => message.message)
    .filter(isCounted);

  expect(counted.length).toBeGreaterThan(0);
  for (const english of counted) {
    const shape = shapeOf(english);
    expect(shape, english).not.toBeNull();
    expect(countedOf(writtenOf(shape, shape.english)), english).toEqual(
      shape.english,
    );
  }
});

test("a counted translation of a file comes back from the boxes as it is written there", async () => {
  const files = readdirSync(FOLDER).filter(
    (file) => file.endsWith(".po") && file !== "en.po",
  );

  for (const file of files) {
    for (const { message, translation } of await messagesOf(file)) {
      if (!translation || !isCounted(message)) continue;
      const boxes = countedOf(translation);
      expect(boxes, translation).not.toBeNull();
      expect(writtenOf(shapeOf(message), boxes), file).toBe(translation);
    }
  }
});
