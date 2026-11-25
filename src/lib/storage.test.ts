import { describe, expect, it } from "vitest";
import { freeable, partLabel } from "./storage";

describe("partLabel", () => {
  it("names a part of the shared folder as the player knows it", () => {
    expect(partLabel("minecraft/1.20.1")).toBe("Minecraft 1.20.1");
    expect(partLabel("neoforge/21.1.249")).toBe("NeoForge 21.1.249");
    expect(partLabel("java/java-runtime-gamma")).toBe(
      "Java java-runtime-gamma",
    );
  });

  it("leaves a part it does not know as it is", () => {
    expect(partLabel("other/1.0")).toBe("other/1.0");
    expect(partLabel("loose")).toBe("loose");
  });
});

describe("freeable", () => {
  it("says Nothing for no bytes and a size otherwise", () => {
    expect(freeable(0)).toBe("Nothing");
    expect(freeable(2_500_000)).toBe("2.5 MB");
  });
});
