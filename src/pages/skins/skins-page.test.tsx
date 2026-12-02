import { emit } from "@tauri-apps/api/event";
import { act, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure, showSaved } from "@/components/toasts/show";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { Profile } from "@/lib/auth";
import { hexOf } from "@/lib/skin-model/paint";
import type { OfferedSkins, PlayerSkin, SavedSkin } from "@/lib/skins";
import { deferred, fails } from "@/test/backend";
import { renderWith } from "@/test/render";
import { sizeEveryElement } from "@/test/sized";
import { SkinsPage } from "./skins-page";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showSaved: vi.fn(),
}));
vi.mock("@/lib/skin-model/renderer", () => ({
  createSkinRenderer: () => null,
}));
vi.mock("@/lib/skin-model/sheets", async (original) => ({
  ...(await original<typeof import("@/lib/skin-model/sheets")>()),
  loadSheet: () => Promise.resolve(document.createElement("canvas")),
  pixelsOf: () => new Uint8ClampedArray(64 * 64 * 4),
}));

const TEXTURES = "https://textures.minecraft.net/texture";
const PICTURE = "data:image/png;base64,AAAA";
const PAINTED = "UEFJTlQ=";

const STEVE: Profile = {
  name: "Steve",
  uuid: "abc",
  skinUrl: `${TEXTURES}/aaaa`,
  skinTexture: "aaaa",
  skinVariant: "classic",
  membership: "member",
  appReachable: true,
  offline: false,
};

const WINTER: SavedSkin = {
  id: "0123456789abcdef",
  name: "Winter coat",
  variant: "slim",
  texture: null,
  picture: PICTURE,
};

const OFFERED: OfferedSkins = {
  defaults: [
    {
      name: "Steve",
      texture: "5555",
      url: `${TEXTURES}/5555`,
      variant: "classic",
    },
    { name: "Alex", texture: "a1ec", url: `${TEXTURES}/a1ec`, variant: "slim" },
  ],
  trending: [
    {
      texture: "bbbb",
      url: `${TEXTURES}/bbbb`,
      variant: "slim",
      players: 30559,
    },
  ],
};

interface Setup {
  profile?: Profile;
  saved?: SavedSkin[];
  offered?: OfferedSkins;
  playing?: boolean;
  commands?: Record<string, unknown>;
}

function renderPage({
  profile = STEVE,
  saved = [WINTER],
  offered = OFFERED,
  playing = false,
  commands = {},
}: Setup = {}) {
  const worn = vi.fn();
  const state = {
    profile,
    session: { worn },
    library: { playing: playing ? "createrington" : null },
  } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <SkinsPage notice={null} />
    </InstanceContext.Provider>,
    { skins_saved: saved, skins_offered: offered, ...commands },
  );
  return { ...rendered, worn };
}

function tilesOf(group: string): string[] {
  const section = screen.getByRole("region", { name: group });
  return within(section)
    .getAllByRole("button")
    .map((tile) => tile.getAttribute("aria-label") ?? tile.textContent ?? "");
}

function stage(): HTMLElement {
  return screen.getByRole("region", { name: "Picked skin" });
}

function nameField(within_: HTMLElement): HTMLInputElement {
  return within(within_).getByRole("textbox", { name: "Name of the skin" });
}

function title(): string | null {
  const heading = within(stage()).queryByRole("heading");
  return heading ? heading.textContent : nameField(stage()).value;
}

function buttonOf(name: string): HTMLButtonElement {
  return within(stage()).getByRole("button", { name });
}

function editor(): HTMLElement {
  return screen.getByRole("dialog", { name: "Skin editor" });
}

function addDialog(): HTMLElement | null {
  return screen.queryByRole("dialog", { name: "Add skin" });
}

async function adding(user: UserEvent, tab?: string): Promise<HTMLElement> {
  await user.click(await screen.findByRole("button", { name: "Add" }));
  const dialog = screen.getByRole("dialog", { name: "Add skin" });
  if (tab) await user.click(within(dialog).getByRole("tab", { name: tab }));
  return dialog;
}

async function listening() {
  await act(async () => {
    await new Promise((done) => setTimeout(done, 0));
  });
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
  vi.mocked(showSaved).mockReset();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  vi.spyOn(HTMLCanvasElement.prototype, "toDataURL").mockReturnValue(
    `data:image/png;base64,${PAINTED}`,
  );
});

describe("SkinsPage", () => {
  test("shows the skin in use first, then the kept, the default and the trending ones", async () => {
    renderPage();

    await waitFor(() =>
      expect(tilesOf("My skins")).toEqual([
        "Steve, applied",
        "Winter coat",
        "New skin",
      ]),
    );
    await waitFor(() => expect(tilesOf("Default")).toEqual(["Steve", "Alex"]));
    expect(tilesOf("Trending")).toEqual([
      "Trending skin, Worn by 30,559 players",
    ]);
    expect(title()).toBe("Steve");
    expect(buttonOf("Applied").disabled).toBe(true);
    expect(within(stage()).getAllByText("Applied")).toHaveLength(1);
  });

  test("hides the trending row when there is no list", async () => {
    renderPage({ offered: { ...OFFERED, trending: [] } });

    await waitFor(() => expect(tilesOf("Default")).toHaveLength(2));
    expect(screen.queryByRole("region", { name: "Trending" })).toBeNull();
  });

  test("puts a picked skin on the account with the arms it shows", async () => {
    const wearing: Profile = {
      ...STEVE,
      skinUrl: `${TEXTURES}/bbbb`,
      skinTexture: "bbbb",
    };
    const { user, backend, worn } = renderPage({
      commands: { skin_wear: wearing },
    });
    const trending = await screen.findByRole("button", {
      name: "Trending skin, Worn by 30,559 players",
    });

    await user.click(trending);
    expect(title()).toBe("Trending skin");
    expect(
      within(stage())
        .getByRole("radio", { name: "Slim" })
        .getAttribute("aria-checked"),
    ).toBe("true");
    await user.click(within(stage()).getByRole("radio", { name: "Classic" }));
    await user.click(within(stage()).getByRole("button", { name: "Apply" }));

    await waitFor(() => expect(worn).toHaveBeenCalledExactlyOnceWith(wearing));
    expect(backend.argsOf("skin_wear")).toEqual([
      { source: { from: "texture", texture: "bbbb" }, variant: "classic" },
    ]);
    expect(showSaved).toHaveBeenCalledOnce();
  });

  test("says why when Minecraft does not take the skin", async () => {
    const refused = {
      kind: "skin-too-often",
      message: "Try again in a minute.",
    };
    const { user, worn } = renderPage({
      commands: { skin_wear: fails(refused) },
    });

    await user.click(await screen.findByRole("button", { name: "Alex" }));
    await user.click(within(stage()).getByRole("button", { name: "Apply" }));

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(refused));
    expect(worn).not.toHaveBeenCalled();
    expect(buttonOf("Apply").disabled).toBe(false);
  });

  test("holds a change back while the game runs", async () => {
    const { user, backend } = renderPage({ playing: true });

    await user.click(await screen.findByRole("button", { name: "Alex" }));
    const use = within(stage()).getByRole("button", { name: "Apply" });
    await user.click(use);

    expect(use.getAttribute("aria-disabled")).toBe("true");
    expect(backend.argsOf("skin_wear")).toEqual([]);
  });

  test("removes a kept skin after asking", async () => {
    const { user, backend } = renderPage({ commands: { skin_remove: null } });

    await user.click(
      await screen.findByRole("button", { name: "Winter coat" }),
    );
    await user.click(within(stage()).getByRole("button", { name: "Remove" }));
    const dialog = screen.getByRole("alertdialog");
    expect(dialog.textContent).toContain(
      "Winter coat is removed from the launcher",
    );
    backend.answer("skins_saved", []);
    await user.click(within(dialog).getByRole("button", { name: "Remove" }));

    await waitFor(() =>
      expect(tilesOf("My skins")).toEqual(["Steve, applied", "New skin"]),
    );
    expect(backend.argsOf("skin_remove")).toEqual([{ id: WINTER.id }]);
  });

  test("names a kept skin anew from its name on the stage", async () => {
    const renamed: SavedSkin = { ...WINTER, name: "Summer coat" };
    const { user, backend } = renderPage({
      commands: {
        skin_rename: () => {
          backend.answer("skins_saved", [renamed]);
          return renamed;
        },
      },
    });

    await user.click(
      await screen.findByRole("button", { name: "Winter coat" }),
    );
    await user.clear(nameField(stage()));
    await user.type(nameField(stage()), "Summer coat{Enter}");

    await waitFor(() => expect(tilesOf("My skins")).toContain("Summer coat"));
    expect(backend.argsOf("skin_rename")).toEqual([
      { id: WINTER.id, name: "Summer coat" },
    ]);
    expect(title()).toBe("Summer coat");
  });

  test("shows the typed name while the launcher takes it, and the old one again when it is refused", async () => {
    const taking = deferred<SavedSkin>();
    const refused = { kind: "save", message: "The skin could not be saved." };
    const { user, backend } = renderPage({
      commands: { skin_rename: taking.promise },
    });

    await user.click(
      await screen.findByRole("button", { name: "Winter coat" }),
    );
    await user.clear(nameField(stage()));
    await user.type(nameField(stage()), "Summer coat{Enter}");
    await waitFor(() => expect(backend.argsOf("skin_rename")).toHaveLength(1));

    expect(title()).toBe("Summer coat");
    taking.resolve({ ...WINTER, name: "Summer coat" });
    await waitFor(() => expect(tilesOf("My skins")).toContain("Winter coat"));
    await waitFor(() => expect(title()).toBe("Winter coat"));

    backend.answer("skin_rename", fails(refused));
    await user.clear(nameField(stage()));
    await user.type(nameField(stage()), "Autumn coat{Enter}");

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(refused));
    await waitFor(() => expect(title()).toBe("Winter coat"));
  });

  test("keeps the name when the typing is given up or leaves nothing", async () => {
    const { user, backend } = renderPage();

    await user.click(
      await screen.findByRole("button", { name: "Winter coat" }),
    );
    await user.type(nameField(stage()), " of mine{Escape}");
    expect(title()).toBe("Winter coat");
    await user.clear(nameField(stage()));
    await user.tab();

    expect(title()).toBe("Winter coat");
    expect(backend.argsOf("skin_rename")).toEqual([]);
  });

  test("starts the naming from the menu of a kept skin", async () => {
    const { user } = renderPage();

    await user.pointer({
      keys: "[MouseRight]",
      target: await screen.findByRole("button", { name: "Winter coat" }),
    });
    await user.click(await screen.findByRole("menuitem", { name: "Rename" }));

    await waitFor(() =>
      expect(document.activeElement).toBe(nameField(stage())),
    );
    expect(title()).toBe("Winter coat");
  });

  test("keeps a file the player opens and picks it", async () => {
    const opened: SavedSkin = {
      ...WINTER,
      id: "fedcba9876543210",
      name: "Mine",
    };
    const { user, backend } = renderPage({
      commands: {
        "plugin:dialog|open": "C:\\skins\\Mine.png",
        skin_add: () => {
          backend.answer("skins_saved", [opened, WINTER]);
          return opened;
        },
      },
    });

    const dialog = await adding(user);
    await user.click(within(dialog).getByRole("button", { name: "Browse" }));

    await waitFor(() => expect(title()).toBe("Mine"));
    expect(backend.argsOf("skin_add")).toEqual([
      { path: "C:\\skins\\Mine.png" },
    ]);
    expect(addDialog()).toBeNull();
  });

  test("keeps asking for a file when none was chosen", async () => {
    const { user, backend } = renderPage({
      commands: { "plugin:dialog|open": null },
    });

    const dialog = await adding(user);
    await user.click(within(dialog).getByRole("button", { name: "Browse" }));

    await waitFor(() =>
      expect(backend.argsOf("plugin:dialog|open")).toHaveLength(1),
    );
    await listening();
    expect(addDialog()).toBe(dialog);
    expect(backend.argsOf("skin_add")).toEqual([]);
  });

  test("keeps a file dropped while it asks for one", async () => {
    const { user, backend } = renderPage({ commands: { skin_add: WINTER } });
    await adding(user);
    await listening();

    await act(() =>
      emit("tauri://drag-drop", {
        paths: ["C:\\skins\\Coat.png"],
        position: { x: 1, y: 1 },
      }),
    );

    await waitFor(() => expect(addDialog()).toBeNull());
    expect(backend.argsOf("skin_add")).toEqual([
      { path: "C:\\skins\\Coat.png" },
    ]);
  });

  test("takes no dropped file while it asks for a player", async () => {
    const { user, backend } = renderPage({ commands: { skin_add: WINTER } });
    const dialog = await adding(user, "Player");
    await listening();

    await act(() =>
      emit("tauri://drag-drop", {
        paths: ["C:\\skins\\Coat.png"],
        position: { x: 1, y: 1 },
      }),
    );
    await listening();

    expect(addDialog()).toBe(dialog);
    expect(backend.argsOf("skin_add")).toEqual([]);
    expect(screen.queryByText("Drop to import")).toBeNull();
  });

  test("starts a new skin blank, or from the skin picked for it", async () => {
    const { user } = renderPage();

    const blank = await adding(user, "New");
    expect(
      within(blank)
        .getByRole("button", { name: "Blank" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    await user.click(within(blank).getByRole("button", { name: "Create" }));

    expect(nameField(editor()).value).toBe("My skin");
    await waitFor(() => expect(addDialog()).toBeNull());
    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );

    const based = await adding(user, "New");
    await user.click(within(based).getByRole("button", { name: "Alex" }));
    await user.click(within(based).getByRole("button", { name: "Create" }));

    await waitFor(() =>
      expect(nameField(editor()).value).toBe("Alex (edited)"),
    );
    expect(
      within(editor())
        .getByRole("radio", { name: "Slim" })
        .getAttribute("aria-checked"),
    ).toBe("true");
  });

  test("offers the applied skin first to start from, and never twice", async () => {
    const { user } = renderPage({
      profile: {
        ...STEVE,
        name: "Notch",
        skinUrl: `${TEXTURES}/a1ec`,
        skinTexture: "a1ec",
      },
    });

    const dialog = await adding(user, "New");

    expect(
      within(dialog)
        .getAllByRole("button", { pressed: false })
        .map((tile) => tile.getAttribute("aria-label")),
    ).toEqual(["Notch, applied", "Steve", "A trending skin"]);
  });

  test("starts a copy of the applied skin and leaves the kept one as it is", async () => {
    const { user, backend } = renderPage({
      saved: [{ ...WINTER, texture: "aaaa" }],
      commands: { skin_keep: { ...WINTER, id: "bbbbbbbbbbbbbbbb" } },
    });

    const dialog = await adding(user, "New");
    await user.click(
      within(dialog).getByRole("button", { name: "Winter coat, applied" }),
    );
    await user.click(within(dialog).getByRole("button", { name: "Create" }));
    await waitFor(() => expect(nameField(editor()).value).toBe("Winter coat"));
    await user.click(within(editor()).getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(backend.argsOf("skin_keep")).toEqual([
        {
          name: "Winter coat",
          variant: "slim",
          image: PAINTED,
          replaces: null,
        },
      ]),
    );
  });

  test("says so when the kept skins cannot be read", async () => {
    renderPage({
      commands: {
        skins_saved: fails({
          kind: "read",
          message: "Your skins could not be read.",
        }),
      },
    });

    expect(
      await screen.findByText("Your skins could not be read."),
    ).toBeDefined();
  });

  test("paints a new skin, keeps it, and keeps the next save in the same place", async () => {
    const kept: SavedSkin = {
      ...WINTER,
      id: "aaaaaaaaaaaaaaaa",
      name: "My skin",
    };
    const { user, backend } = renderPage({ commands: { skin_keep: kept } });

    await user.click(
      (await screen.findAllByRole("button", { name: "New skin" }))[0],
    );
    expect(
      within(within(editor()).getByRole("toolbar", { name: "Tools" }))
        .getAllByRole("button", { pressed: true })
        .map((tool) => tool.getAttribute("aria-label")),
    ).toEqual(["Pencil", "Pixel grid"]);
    await user.click(within(editor()).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(showSaved).toHaveBeenCalledOnce());
    await user.click(within(editor()).getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.argsOf("skin_keep")).toHaveLength(2));
    expect(backend.argsOf("skin_keep")).toEqual([
      { name: "My skin", variant: "classic", image: PAINTED, replaces: null },
      {
        name: "My skin",
        variant: "classic",
        image: PAINTED,
        replaces: kept.id,
      },
    ]);
  });

  test("names a skin in the editor and asks before a new name is left unsaved", async () => {
    const kept: SavedSkin = { ...WINTER, name: "Night coat" };
    const { user, backend } = renderPage({ commands: { skin_keep: kept } });

    await user.click(
      await screen.findByRole("button", { name: "Winter coat" }),
    );
    await user.click(within(stage()).getByRole("button", { name: "Edit" }));
    await screen.findByRole("dialog", { name: "Skin editor" });
    expect(nameField(editor()).value).toBe("Winter coat");
    await user.clear(nameField(editor()));
    await user.type(nameField(editor()), "Night coat{Enter}");
    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );
    await user.click(
      within(screen.getByRole("alertdialog")).getByRole("button", {
        name: "Cancel",
      }),
    );
    await user.click(within(editor()).getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(backend.argsOf("skin_keep")).toEqual([
        {
          name: "Night coat",
          variant: "slim",
          image: PAINTED,
          replaces: WINTER.id,
        },
      ]),
    );
    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("opens the skin of a player in the editor under the player's name", async () => {
    const kept: SavedSkin = {
      ...WINTER,
      id: "cccccccccccccccc",
      name: "Notch",
    };
    const { user, backend } = renderPage({
      commands: {
        skin_of_player: {
          name: "Notch",
          texture: "dddd",
          url: `${TEXTURES}/dddd`,
          variant: "slim",
        },
        skin_keep: kept,
      },
    });

    const asking = await adding(user, "Player");
    const open = within(asking).getByRole("button", {
      name: "Open",
    });
    expect((open as HTMLButtonElement).disabled).toBe(true);
    await user.type(
      within(asking).getByRole("textbox", { name: "Player name" }),
      " notch{Enter}",
    );

    await screen.findByRole("dialog", { name: "Skin editor" });
    await waitFor(() => expect(addDialog()).toBeNull());
    expect(backend.argsOf("skin_of_player")).toEqual([{ name: "notch" }]);
    expect(nameField(editor()).value).toBe("Notch");
    expect(
      within(editor())
        .getByRole("radio", { name: "Slim" })
        .getAttribute("aria-checked"),
    ).toBe("true");
    await user.click(within(editor()).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(backend.argsOf("skin_keep")).toEqual([
        { name: "Notch", variant: "slim", image: PAINTED, replaces: null },
      ]),
    );
  });

  test("says in the dialog why a player's skin could not be had, and lets the name be typed again", async () => {
    const nobody = {
      kind: "no-such-player",
      message: "No player goes by that name.",
    };
    const { user, backend } = renderPage({
      commands: { skin_of_player: fails(nobody) },
    });

    const asking = await adding(user, "Player");
    const field = within(asking).getByRole("textbox", { name: "Player name" });
    await user.type(field, "Nobody");
    await user.click(within(asking).getByRole("button", { name: "Open" }));

    await within(asking).findByText("No player goes by that name.");
    expect(screen.queryByRole("dialog", { name: "Skin editor" })).toBeNull();
    expect(showFailure).not.toHaveBeenCalled();
    await user.type(field, "y");
    expect(within(asking).queryByText(nobody.message)).toBeNull();
    await user.click(within(asking).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(addDialog()).toBeNull());
    expect(backend.argsOf("skin_of_player")).toEqual([{ name: "Nobody" }]);
  });

  test("repaints a kept skin in its place and wears it from the editor", async () => {
    const wearing: Profile = { ...STEVE, skinUrl: `${TEXTURES}/cccc` };
    const { user, backend, worn } = renderPage({
      commands: { skin_keep: WINTER, skin_wear: wearing },
    });

    await user.click(
      await screen.findByRole("button", { name: "Winter coat" }),
    );
    await user.click(within(stage()).getByRole("button", { name: "Edit" }));
    await screen.findByRole("dialog", { name: "Skin editor" });
    await user.click(within(editor()).getByRole("radio", { name: "Classic" }));
    await user.click(within(editor()).getByRole("button", { name: "Apply" }));

    await waitFor(() => expect(worn).toHaveBeenCalledExactlyOnceWith(wearing));
    expect(backend.argsOf("skin_keep")).toEqual([
      {
        name: "Winter coat",
        variant: "classic",
        image: PAINTED,
        replaces: WINTER.id,
      },
    ]);
    expect(backend.argsOf("skin_wear")).toEqual([
      { source: { from: "saved", id: WINTER.id }, variant: "classic" },
    ]);
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Skin editor" })).toBeNull(),
    );
  });

  test("a skin that was kept but could not be put on is saved in its place the next time", async () => {
    const kept: SavedSkin = {
      ...WINTER,
      id: "bbbbbbbbbbbbbbbb",
      name: "My skin",
    };
    const refused = { kind: "unreachable", message: "No connection." };
    const { user, backend, worn } = renderPage({
      commands: { skin_keep: kept, skin_wear: fails(refused) },
    });

    await user.click(
      (await screen.findAllByRole("button", { name: "New skin" }))[0],
    );
    await user.click(within(editor()).getByRole("button", { name: "Apply" }));
    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(refused));
    expect(worn).not.toHaveBeenCalled();
    await user.click(within(editor()).getByRole("button", { name: "Save" }));

    await waitFor(() => expect(backend.argsOf("skin_keep")).toHaveLength(2));
    expect(backend.argsOf("skin_keep")[1]).toEqual({
      name: "My skin",
      variant: "classic",
      image: PAINTED,
      replaces: kept.id,
    });
    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );
    expect(screen.queryByRole("alertdialog")).toBeNull();
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Skin editor" })).toBeNull(),
    );
  });

  test("picks tools by their keys and asks before unsaved paint is left", async () => {
    const { user } = renderPage();

    await user.click(
      (await screen.findAllByRole("button", { name: "New skin" }))[0],
    );
    await user.keyboard("e");
    expect(
      within(editor())
        .getByRole("button", { name: "Eraser" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    await user.keyboard("m");
    expect(
      within(editor())
        .getByRole("button", { name: "Mirror" })
        .getAttribute("aria-pressed"),
    ).toBe("true");

    await user.click(within(editor()).getByRole("radio", { name: "Slim" }));
    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );
    const asking = screen.getByRole("alertdialog");
    expect(asking.textContent).toContain("Discard changes?");
    await user.click(within(asking).getByRole("button", { name: "Cancel" }));
    expect(editor()).toBeDefined();

    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );
    const asked = screen.getByRole("alertdialog");
    within(asked).getByRole("button", { name: "Cancel" }).focus();
    await user.tab();
    expect(document.activeElement).toBe(
      within(asked).getByRole("button", { name: "Discard" }),
    );
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(editor()).toBeDefined();

    await user.click(
      within(editor()).getByRole("button", { name: "Close the editor" }),
    );
    await user.click(
      within(screen.getByRole("alertdialog")).getByRole("button", {
        name: "Discard",
      }),
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Skin editor" })).toBeNull(),
    );
  });

  test("saves the painted skin as a file where the player says", async () => {
    const { user, backend } = renderPage({
      commands: {
        "plugin:dialog|save": "C:\\skins\\New skin.png",
        skin_export: null,
      },
    });

    await user.click(
      (await screen.findAllByRole("button", { name: "New skin" }))[0],
    );
    await user.click(within(editor()).getByRole("button", { name: "Export" }));

    await waitFor(() =>
      expect(backend.argsOf("skin_export")).toEqual([
        { path: "C:\\skins\\New skin.png", image: PAINTED },
      ]),
    );
  });
});

describe("the sheet of the skin editor", () => {
  sizeEveryElement(600, 600);

  test("keeps naming the pixel under the pointer while the right button is held", async () => {
    const { user } = renderPage();

    await user.click(
      (await screen.findAllByRole("button", { name: "New skin" }))[0],
    );
    const sheet = within(editor()).getByRole("img", {
      name: "The skin as a flat picture, to paint on",
    });
    await user.pointer([
      { target: sheet, coords: { clientX: 198, clientY: 198 } },
      { keys: "[MouseRight>]", target: sheet },
    ]);
    expect(within(editor()).getByText("Body, front")).toBeDefined();
    expect(sheet.parentElement?.style.cursor).toBe("grabbing");
    await user.pointer([
      { target: sheet, coords: { clientX: 109, clientY: 109 } },
      { keys: "[/MouseRight]", target: sheet },
    ]);

    expect(within(editor()).getByText("Head, front")).toBeDefined();
    expect(sheet.parentElement?.style.cursor).toBe("");
  });
});

describe("the skin editor", () => {
  sizeEveryElement(600, 600);

  const FIT = (600 - 32) / 64;
  const GREY = hexOf(200, 200, 200);
  const BLUE = hexOf(58, 123, 213);
  const MINT = hexOf(0, 255, 136);

  function at(x: number, y: number) {
    return {
      clientX: Math.round(16 + (x + 0.5) * FIT),
      clientY: Math.round(16 + (y + 0.5) * FIT),
    };
  }

  function sheet(): HTMLElement {
    return within(editor()).getByRole("img", {
      name: "The skin as a flat picture, to paint on",
    });
  }

  function button(name: string): HTMLButtonElement {
    return within(editor()).getByRole("button", { name });
  }

  function says(text: string) {
    expect(within(editor()).getByText(text)).toBeDefined();
  }

  async function open(user: ReturnType<typeof renderPage>["user"]) {
    await user.click(
      (await screen.findAllByRole("button", { name: "New skin" }))[0],
    );
  }

  test("paints a pixel, lets it be undone and remembers the colour used", async () => {
    const { user } = renderPage();
    await open(user);
    expect(button("Undo").disabled).toBe(true);

    await user.pointer([
      { keys: "[MouseLeft>]", target: sheet(), coords: at(10, 10) },
      { keys: "[/MouseLeft]", target: sheet() },
    ]);

    expect(button("Undo").disabled).toBe(false);
    const used = within(editor()).getByRole("group", {
      name: "Recent colors",
    });
    expect(within(used).getAllByRole("button")).toHaveLength(1);
    await user.click(button("Undo"));
    expect(button("Undo").disabled).toBe(true);
  });

  test("hides a part, says why nothing paints on it and shows it again", async () => {
    const { user } = renderPage();
    await open(user);

    await user.click(button("Show only the head"));
    await user.pointer({ target: sheet(), coords: at(20, 20) });
    says("Body is hidden. Show it to paint.");
    await user.pointer([
      { keys: "[MouseLeft>]", target: sheet(), coords: at(20, 20) },
      { keys: "[/MouseLeft]", target: sheet() },
    ]);
    expect(button("Undo").disabled).toBe(true);

    expect(button("Show the whole player")).toBeDefined();
    await user.click(button("Show all"));
    await user.pointer({ target: sheet(), coords: at(20, 20) });
    says("Body, front");
    expect(
      within(editor()).queryByRole("button", { name: "Show all" }),
    ).toBeNull();
  });

  test("paints on the layer that is picked and says so on the other", async () => {
    const { user } = renderPage();
    await open(user);

    await user.click(within(editor()).getByRole("radio", { name: "Outer" }));
    await user.pointer({ target: sheet(), coords: at(10, 10) });
    says("The base layer is hidden. Select it to paint.");
    await user.click(within(editor()).getByRole("radio", { name: "Base" }));
    await user.pointer({ target: sheet(), coords: at(42, 10) });
    says("The outer layer is hidden. Select it to paint.");
  });

  test("says that the eraser only works on the outer layer", async () => {
    const { user } = renderPage();
    await open(user);

    await user.click(button("Eraser"));
    await user.pointer({ target: sheet(), coords: at(10, 10) });
    says("Only the outer layer can be erased");
    await user.pointer({ target: sheet(), coords: at(42, 10) });
    says("Head, front, outer layer");
  });

  test("counts what Replace changes and changes it in one step", async () => {
    const { user } = renderPage();
    await open(user);

    await user.click(button("Replace color"));
    await user.pointer({ target: sheet(), coords: at(10, 10) });
    says(`Replace ${GREY} on 384 pixels`);
    await user.pointer([
      { keys: "[MouseLeft>]", target: sheet(), coords: at(10, 10) },
      { keys: "[/MouseLeft]", target: sheet() },
    ]);

    says(`Replace ${BLUE} on 384 pixels`);
    await user.click(button("Undo"));
    expect(button("Undo").disabled).toBe(true);
    await user.pointer({ target: sheet(), coords: at(10, 10) });
    says(`Replace ${GREY} on 384 pixels`);
  });

  test("picks a colour with Alt and keeps the tool", async () => {
    const { user } = renderPage();
    await open(user);

    await user.keyboard("{Alt>}");
    await user.pointer([
      { keys: "[MouseLeft>]", target: sheet(), coords: at(10, 10) },
      { keys: "[/MouseLeft]", target: sheet() },
    ]);
    await user.keyboard("{/Alt}");

    const code = within(editor()).getByRole<HTMLInputElement>("textbox", {
      name: "Color code",
    });
    expect(code.value).toBe(GREY);
    expect(button("Pencil").getAttribute("aria-pressed")).toBe("true");
    expect(button("Undo").disabled).toBe(true);
  });

  test("takes a typed colour code and gives a wrong one up", async () => {
    const { user } = renderPage();
    await open(user);
    const code = within(editor()).getByRole<HTMLInputElement>("textbox", {
      name: "Color code",
    });

    await user.clear(code);
    await user.type(code, "0f8{Enter}");
    expect(code.value).toBe(MINT);
    await user.clear(code);
    await user.type(code, "green{Enter}");
    expect(code.value).toBe(MINT);
  });

  test("moves with Space instead of painting, also after a button was clicked", async () => {
    const { user } = renderPage();
    await open(user);

    await user.click(button("Mirror"));
    await user.pointer({ target: sheet(), coords: at(10, 10) });
    await user.keyboard("[Space>]");
    await user.pointer([
      { keys: "[MouseLeft>]", target: sheet(), coords: at(10, 10) },
      { target: sheet(), coords: at(14, 12) },
      { keys: "[/MouseLeft]", target: sheet() },
    ]);
    await user.keyboard("[/Space]");

    expect(button("Undo").disabled).toBe(true);
    expect(button("Mirror").getAttribute("aria-pressed")).toBe("true");
  });

  test("swaps the sheet and the model and speaks for the large one", async () => {
    const { user } = renderPage();
    await open(user);
    says("Scroll to zoom, hold Space and drag to move");

    await user.click(button("Swap views"));
    says("Drag beside the player to rotate, scroll to zoom");
    await user.keyboard("v");
    says("Scroll to zoom, hold Space and drag to move");
  });

  test("keeps the skin that was picked while a player was looked for", async () => {
    const looking = deferred<PlayerSkin>();
    const { user } = renderPage({
      commands: { skin_of_player: looking.promise },
    });
    await open(user);
    await user.click(button("Copy parts"));
    const dialog = await screen.findByRole("dialog", {
      name: "Copy parts",
    });

    await user.type(
      within(dialog).getByRole("textbox", { name: "Player name" }),
      "Notch",
    );
    await user.click(within(dialog).getByRole("button", { name: "Search" }));
    await user.click(within(dialog).getByRole("button", { name: "Alex" }));
    looking.resolve({
      name: "Notch",
      texture: "dddd",
      url: `${TEXTURES}/dddd`,
      variant: "slim",
    });

    await within(dialog).findByRole("button", { name: "Search" });
    expect(
      within(dialog)
        .getByRole("button", { name: "Alex" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });

  test("takes a part from another skin as one step and asks before it is lost", async () => {
    const { user } = renderPage();
    await open(user);

    await user.click(button("Copy parts"));
    const dialog = await screen.findByRole("dialog", {
      name: "Copy parts",
    });
    const take = await within(dialog).findByRole<HTMLButtonElement>("button", {
      name: "Copy head",
    });
    await user.click(
      within(dialog).getByRole("button", { name: "Select the body" }),
    );
    expect(take.textContent).toBe("Copy 2 parts");
    await user.click(
      within(dialog).getByRole("button", { name: "Deselect the body" }),
    );
    await user.click(
      within(dialog).getByRole("button", { name: "Deselect the head" }),
    );
    expect(take.textContent).toBe("Copy parts");
    expect(take.disabled).toBe(true);
    await user.click(
      within(dialog).getByRole("button", { name: "Select the head" }),
    );
    await waitFor(() => expect(take.disabled).toBe(false));
    await user.click(take);

    await waitFor(() => expect(button("Undo").disabled).toBe(false));
    await user.click(button("Close the editor"));
    expect(
      within(screen.getByRole("alertdialog")).getByText("Discard changes?"),
    ).toBeDefined();
    await user.click(
      within(screen.getByRole("alertdialog")).getByRole("button", {
        name: "Cancel",
      }),
    );
    await user.click(button("Undo"));
    expect(button("Undo").disabled).toBe(true);
  });
});
