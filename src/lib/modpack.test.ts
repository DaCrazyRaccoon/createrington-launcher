import { describe, expect, test } from "vitest";
import type { Instance } from "./instances";
import { modpackOf, withFallbackIcon } from "./modpack";

const PUBLISHED = "https://media.forgecdn.net/avatars/pack.png";

function instance(iconUrl?: string | null): Instance {
  return {
    id: "a",
    name: "Createrington Rails 'n Sails",
    origin: { source: "createrington" },
    slug: "createrington",
    createdAt: 1_790_000_000,
    project:
      iconUrl === undefined
        ? null
        : {
            name: "Createrington Rails 'n Sails",
            summary: null,
            iconUrl,
            url: "https://www.curseforge.com/minecraft/modpacks/createrington",
          },
  };
}

describe("modpackOf", () => {
  test("shows the icon the modpack's project publishes, with the launcher's own art to fall back on", () => {
    const modpack = modpackOf(instance(PUBLISHED));

    expect(modpack.name).toBe("Createrington Rails 'n Sails");
    expect(modpack.icon).toBe(PUBLISHED);
    expect(modpack.fallbackIcon).not.toBe(PUBLISHED);
    expect(modpack.fallbackIcon).toBeTruthy();
    expect(modpack.wordmark).toBeTruthy();
    expect(modpack.picture).toBeTruthy();
  });

  test("shows the launcher's own art for an instance without a project or without an icon", () => {
    for (const bare of [instance(), instance(null), instance("")]) {
      const modpack = modpackOf(bare);

      expect(modpack.icon).toBe(modpack.fallbackIcon);
      expect(modpack.icon).toBeTruthy();
    }
  });
});

describe("withFallbackIcon", () => {
  test("swaps only the icon", () => {
    const modpack = modpackOf(instance(PUBLISHED));

    expect(withFallbackIcon(modpack)).toEqual({
      ...modpack,
      icon: modpack.fallbackIcon,
    });
  });
});
