import { describe, expect, test } from "vitest";
import { gameDetails, playedLabel } from "./overview";

describe("gameDetails", () => {
  test("names the loader with its version and the Minecraft version", () => {
    expect(
      gameDetails({
        minecraftVersion: "1.21.1",
        loader: "neoforge",
        loaderVersion: "21.1.249",
      }),
    ).toBe("NeoForge 21.1.249 · Minecraft 1.21.1");
  });

  test("plain Minecraft has no loader", () => {
    expect(
      gameDetails({
        minecraftVersion: "1.21.1",
        loader: null,
        loaderVersion: null,
      }),
    ).toBe("Minecraft 1.21.1");
  });

  test("a loader without a known version is named alone", () => {
    expect(
      gameDetails({
        minecraftVersion: "1.20.1",
        loader: "forge",
        loaderVersion: null,
      }),
    ).toBe("Forge · Minecraft 1.20.1");
  });

  test("nothing is known before the pack is", () => {
    expect(gameDetails(null)).toBeNull();
  });
});

describe("playedLabel", () => {
  test("less than a minute is said so", () => {
    expect(playedLabel(0)).toBe("Under a minute");
    expect(playedLabel(59)).toBe("Under a minute");
  });

  test("less than an hour is in whole minutes", () => {
    expect(playedLabel(60)).toBe("1 minute");
    expect(playedLabel(119)).toBe("1 minute");
    expect(playedLabel(37 * 60 + 30)).toBe("37 minutes");
  });

  test("an hour and more has one decimal, dropped when it is zero", () => {
    expect(playedLabel(3600)).toBe("1 hour");
    expect(playedLabel(5400)).toBe("1.5 hours");
    expect(playedLabel(48.2 * 3600)).toBe("48.2 hours");
    expect(playedLabel(100 * 3600)).toBe("100 hours");
  });

  test("is written in English whatever the machine's locale", () => {
    expect(playedLabel(1234.5 * 3600)).toBe("1,234.5 hours");
  });
});
