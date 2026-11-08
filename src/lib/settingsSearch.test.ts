import { describe, expect, test } from "vitest";
import {
  SETTINGS,
  searchesSettings,
  searchSettings,
  type SearchedSection,
} from "./settingsSearch";

const SECTIONS: SearchedSection[] = [
  { id: "game", label: "Game" },
  { id: "appearance", label: "Appearance" },
  { id: "integrations", label: "Integrations" },
  { id: "troubleshooting", label: "Troubleshooting" },
];

function names(text: string, sections = SECTIONS) {
  return searchSettings(sections, text).map(({ section, settings }) => [
    section.id,
    settings.map(({ name }) => name),
  ]);
}

describe("searchSettings", () => {
  test("finds a row by an extra word it does not show", () => {
    expect(names("ram")).toEqual([["game", ["Memory allocation"]]]);
    expect(names("flags")).toEqual([["game", ["Java arguments"]]]);
  });

  test("groups rows under their section in the order they are shown", () => {
    expect(names("discord")).toEqual([
      [
        "integrations",
        [
          "Rich Presence",
          "Show the instance on Discord",
          "Show the server on Discord",
        ],
      ],
    ]);
  });

  test("matches the start of words only", () => {
    expect(names("ram").flatMap(([, found]) => found)).not.toContain(
      "System window frame",
    );
  });

  test("needs every typed word somewhere in the row", () => {
    expect(names("reset all")).toEqual([
      ["troubleshooting", ["Reset all settings"]],
    ]);
  });

  test("matches the section's own name", () => {
    expect(names("appearance theme")).toEqual([["appearance", ["Theme"]]]);
  });

  test("searches only the sections it is given", () => {
    expect(names("discord", [{ id: "game", label: "Game" }])).toEqual([]);
  });

  test("starts at the shortest search", () => {
    expect(searchesSettings("r")).toBe(false);
    expect(searchSettings(SECTIONS, "r")).toEqual([]);
    expect(searchesSettings(" ra ")).toBe(true);
  });
});

describe("SETTINGS", () => {
  test("every row has an id of its own", () => {
    const ids = Object.values(SETTINGS).flatMap((section) =>
      Object.values(section).map(({ id }) => id),
    );
    expect(new Set(ids).size).toBe(ids.length);
  });
});
