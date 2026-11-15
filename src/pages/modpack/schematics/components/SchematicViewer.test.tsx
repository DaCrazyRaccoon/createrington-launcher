import { screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { createScene, type Scene } from "@/lib/schematic/scene";
import type { Schematic, SchematicViewRow } from "@/lib/schematics";
import { renderWith } from "@/test/render";
import { SchematicViewer } from "./SchematicViewer";

vi.mock("@/lib/schematic/scene", () => ({ createScene: vi.fn() }));

const HOUSE: Schematic = {
  file: "house.nbt",
  name: "house",
  bytes: 2048,
  modifiedAt: 0,
  size: [1, 1, 1],
  blocks: 1,
  damaged: false,
};

const VIEW: SchematicViewRow = {
  atlasUrl: "",
  size: [1, 1, 1],
  palette: [],
  blocks: [],
  blockstates: {},
  models: {},
  atlas: "",
  textures: {},
  opaque: [],
  translucent: [],
  missing: [],
  subLevels: [],
  items: [],
  subLevelItems: [],
  names: {},
  icons: {},
  meshes: {},
  meshData: null,
};

function sceneThatDrawsNothing() {
  return {
    built: Promise.resolve(),
    pick: () => null,
    setHighlight: () => undefined,
    draw: () => undefined,
    animate: () => Promise.resolve(),
    settle: () => Promise.resolve(),
    standingOf: () => null,
    layerStep: () => null,
    duration: () => 0,
    setLit: vi.fn(),
    setLook: () => undefined,
    solids: () => [],
    dispose: () => undefined,
  } satisfies Scene;
}

async function openViewer() {
  const scene = sceneThatDrawsNothing();
  vi.mocked(createScene).mockResolvedValue(scene);
  const rendered = renderWith(
    <SchematicViewer
      instance="first"
      schematic={HOUSE}
      position={1}
      count={1}
      taken={new Set()}
      onStep={() => undefined}
      onClose={() => undefined}
      onDelete={() => Promise.resolve(true)}
      onReveal={() => undefined}
      onSaved={() => undefined}
    />,
    { schematic_view: VIEW },
  );
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Lighting" })).toHaveProperty(
      "disabled",
      false,
    ),
  );
  return { ...rendered, scene };
}

beforeEach(() => {
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
    {} as never,
  );
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("SchematicViewer, the keys of the canvas", () => {
  test("L switches the lighting", async () => {
    const { user, scene } = await openViewer();
    expect(scene.setLit).toHaveBeenLastCalledWith(true);

    await user.keyboard("l");

    expect(scene.setLit).toHaveBeenLastCalledWith(false);
  });

  test("L does nothing while the viewer asks whether to delete", async () => {
    const { user, scene } = await openViewer();
    await user.click(screen.getByRole("button", { name: "Delete" }));
    const alert = screen.getByRole("alertdialog");

    await user.keyboard("l");

    expect(scene.setLit).toHaveBeenCalledTimes(1);
    await user.click(within(alert).getByRole("button", { name: "Cancel" }));
    await user.keyboard("l");
    expect(scene.setLit).toHaveBeenLastCalledWith(false);
  });
});
