import { i18n } from "@lingui/core";
import { expect, test } from "vitest";
import { isSection, SECTION_LABELS, SECTIONS } from "./sections";

test("the sections come in the order the sidebar shows them", () => {
  expect(SECTIONS).toEqual([
    "overview",
    "versions",
    "contents",
    "saves",
    "screenshots",
    "schematics",
    "options",
  ]);
});

test("every section has a label", () => {
  expect(SECTIONS.map((section) => i18n._(SECTION_LABELS[section]))).toEqual([
    "Overview",
    "Versions",
    "Content",
    "Saves",
    "Screenshots",
    "Schematics",
    "Options",
  ]);
});

test.each(SECTIONS)("%s is a section of an instance", (page) => {
  expect(isSection(page)).toBe(true);
});

test.each(["library", "downloads", "servers", "settings"] as const)(
  "%s is not",
  (page) => {
    expect(isSection(page)).toBe(false);
  },
);
