import { describe, expect, test } from "vitest";
import { SITE_LABELS, siteLabel, siteNamed } from "./sites";

describe("siteNamed", () => {
  test("is the site for the two the launcher searches", () => {
    expect(siteNamed("curseforge")).toBe("curseforge");
    expect(siteNamed("modrinth")).toBe("modrinth");
  });

  test("is nothing for a source the launcher does not know", () => {
    expect(siteNamed("hangar")).toBeNull();
    expect(siteNamed("")).toBeNull();
    expect(siteNamed("Modrinth")).toBeNull();
  });
});

describe("siteLabel", () => {
  test("writes a site's name the way the site does", () => {
    expect(siteLabel("curseforge")).toBe("CurseForge");
    expect(siteLabel("modrinth")).toBe("Modrinth");
    expect(SITE_LABELS.curseforge).toBe("CurseForge");
  });

  test("shows an unknown source as it came", () => {
    expect(siteLabel("hangar")).toBe("hangar");
  });
});
