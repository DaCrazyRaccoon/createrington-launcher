import { describe, expect, test } from "vitest";
import { hiddenPages } from "./settings";

const ALL_SHOWN = {
  serversShown: true,
  savesShown: true,
  screenshotsShown: true,
  schematicsShown: true,
};

describe("hiddenPages", () => {
  test("hides nothing before the settings are read", () => {
    expect(hiddenPages(null)).toEqual([]);
  });

  test("hides the pages the player switched off", () => {
    expect(hiddenPages(ALL_SHOWN)).toEqual([]);
    expect(
      hiddenPages({
        ...ALL_SHOWN,
        serversShown: false,
        schematicsShown: false,
      }),
    ).toEqual(["servers", "schematics"]);
  });
});
