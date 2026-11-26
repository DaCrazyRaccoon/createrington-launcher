import { describe, expect, it } from "vitest";
import type { Profile } from "./generated/Profile";
import {
  fileNameOf,
  imageOf,
  isSkinFile,
  isWorn,
  ownSkinsOf,
  paintedNameOf,
  skinOfDefault,
  skinOfProfile,
  skinOfSaved,
  skinOfTrending,
  type SavedSkin,
} from "./skins";

const TEXTURES = "https://textures.minecraft.net/texture";

const STEVE: Profile = {
  name: "Steve",
  uuid: "abc",
  skinUrl: `${TEXTURES}/aaaa`,
  skinTexture: "aaaa",
  skinVariant: "slim",
  membership: "member",
  appReachable: true,
  offline: false,
};

const KEPT: SavedSkin = {
  id: "0123456789abcdef",
  name: "Winter coat",
  variant: "classic",
  texture: null,
  picture: "data:image/png;base64,AAAA",
};

describe("isSkinFile", () => {
  it("is a PNG, whatever the case of its ending", () => {
    expect(isSkinFile("C:\\skins\\Mine.PNG")).toBe(true);
    expect(isSkinFile("C:\\skins\\Mine.jpg")).toBe(false);
  });
});

describe("a skin as the page shows it", () => {
  it("is worn from its kept picture when the player keeps it", () => {
    expect(skinOfSaved(KEPT)).toMatchObject({
      key: "saved:0123456789abcdef",
      name: "Winter coat",
      source: { from: "saved", id: "0123456789abcdef" },
      saved: "0123456789abcdef",
    });
  });

  it("is worn by its texture when it is offered", () => {
    const steve = skinOfDefault({
      name: "Steve",
      texture: "5555",
      url: `${TEXTURES}/5555`,
      variant: "classic",
    });
    const trending = skinOfTrending({
      texture: "bbbb",
      url: `${TEXTURES}/bbbb`,
      variant: "slim",
      players: 12,
    });

    expect(steve).toMatchObject({ name: "Steve", note: "Default skin" });
    expect(steve.source).toEqual({ from: "texture", texture: "5555" });
    expect(trending).toMatchObject({
      name: null,
      caption: "12 players",
      note: "Worn by 12 players",
      variant: "slim",
    });
  });

  it("is the player's own with the arms of the account", () => {
    expect(skinOfProfile(STEVE)).toMatchObject({
      key: "worn",
      name: "Steve",
      variant: "slim",
      source: { from: "texture", texture: "aaaa" },
    });
    expect(
      skinOfProfile({ ...STEVE, skinUrl: null, skinTexture: null }),
    ).toBeNull();
  });
});

describe("fileNameOf", () => {
  it("drops what a file name cannot hold and is never empty", () => {
    expect(fileNameOf('Winter: "coat" <v2>')).toBe("Winter coat v2");
    expect(fileNameOf("a/b\\c|d?e*f")).toBe("abcdef");
    expect(fileNameOf("  ??  ")).toBe("skin");
  });
});

describe("imageOf", () => {
  it("is what follows the comma of a data address", () => {
    expect(imageOf("data:image/png;base64,UEFJTlQ=")).toBe("UEFJTlQ=");
  });
});

describe("paintedNameOf", () => {
  it("names a skin painted from nothing", () => {
    expect(paintedNameOf(null)).toBe("My skin");
  });

  it("keeps the name of a kept skin", () => {
    expect(paintedNameOf(skinOfSaved(KEPT))).toBe("Winter coat");
    expect(paintedNameOf({ ...skinOfSaved(KEPT), name: null })).toBe("My skin");
  });

  it("says that a skin that is not kept was edited, when it has a name", () => {
    const steve = skinOfDefault({
      name: "Steve",
      texture: "5555",
      url: `${TEXTURES}/5555`,
      variant: "classic",
    });
    const trending = skinOfTrending({
      texture: "bbbb",
      url: `${TEXTURES}/bbbb`,
      variant: "slim",
      players: 12,
    });

    expect(paintedNameOf(steve)).toBe("Steve (edited)");
    expect(paintedNameOf(trending)).toBe("My skin");
  });
});

describe("isWorn", () => {
  it("is true for the skin whose texture the account wears", () => {
    const worn = skinOfSaved({ ...KEPT, texture: "aaaa" });
    expect(isWorn(worn, STEVE)).toBe(true);
    expect(isWorn(skinOfSaved(KEPT), STEVE)).toBe(false);
    expect(
      isWorn(skinOfSaved(KEPT), { ...STEVE, skinUrl: null, skinTexture: null }),
    ).toBe(false);
  });
});

describe("ownSkinsOf", () => {
  it("puts the worn skin first, once", () => {
    const other: SavedSkin = { ...KEPT, id: "fedcba9876543210", name: "Other" };
    const worn: SavedSkin = { ...KEPT, texture: "aaaa" };

    expect(ownSkinsOf([other], STEVE).map((skin) => skin.key)).toEqual([
      "worn",
      "saved:fedcba9876543210",
    ]);
    expect(ownSkinsOf([other, worn], STEVE).map((skin) => skin.key)).toEqual([
      "saved:0123456789abcdef",
      "saved:fedcba9876543210",
    ]);
    expect(
      ownSkinsOf([other], { ...STEVE, skinUrl: null, skinTexture: null }),
    ).toHaveLength(1);
  });
});
