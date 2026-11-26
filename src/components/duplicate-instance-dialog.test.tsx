import { screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { showFailure, showSaved } from "@/components/toasts/show";
import type { DuplicateOffer, Instance } from "@/lib/instances";
import { fails, type Commands } from "@/test/backend";
import { renderWith } from "@/test/render";
import {
  DuplicateInstanceDialog,
  type Duplicated,
} from "./duplicate-instance-dialog";

vi.mock("@/components/toasts/show", () => ({
  showFailure: vi.fn(),
  showSaved: vi.fn(),
}));

const ORIGINAL: Duplicated = { id: "trains", name: "Trains" };

const OFFER: DuplicateOffer = { name: "Trains (2)", worldsSize: 2_400_000_000 };

const COPY: Instance = {
  id: "copy",
  name: "Trains (2)",
  origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
  createdAt: 0,
  project: null,
};

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
  vi.mocked(showSaved).mockReset();
});

function renderDialog(commands: Commands = {}) {
  const onClose = vi.fn();
  const rendered = renderWith(
    <DuplicateInstanceDialog instance={ORIGINAL} onClose={onClose} />,
    {
      instance_duplicate_offer: OFFER,
      instance_duplicate: COPY,
      ...commands,
    },
  );
  return { ...rendered, onClose };
}

function nameField(): HTMLInputElement {
  return screen.getByRole("textbox", { name: "Instance name" });
}

function worlds(): HTMLElement {
  return screen.getByRole("checkbox", { name: "Worlds" });
}

function duplicateButton(): HTMLButtonElement {
  return screen.getByRole("button", { name: "Duplicate" });
}

test("offers the free name and the worlds with their size, and copies with both", async () => {
  const { user, backend, onClose } = renderDialog();

  expect(screen.getByText("Duplicate Trains")).toBeTruthy();
  await waitFor(() => expect(nameField().value).toBe("Trains (2)"));
  expect(screen.getByText("2.4 GB")).toBeTruthy();
  expect(worlds().getAttribute("aria-checked")).toBe("true");
  expect(backend.argsOf("instance_duplicate_offer")).toEqual([
    { instance: "trains" },
  ]);

  await user.click(duplicateButton());

  expect(onClose).toHaveBeenCalledTimes(1);
  expect(backend.argsOf("instance_duplicate")).toEqual([
    { instance: "trains", name: "Trains (2)", worlds: true },
  ]);
  await waitFor(() =>
    expect(showSaved).toHaveBeenCalledWith("Instance duplicated", "Trains (2)"),
  );
  expect(showFailure).not.toHaveBeenCalled();
});

test("copies under the typed name, trimmed, on Enter and without the worlds when unticked", async () => {
  const { user, backend } = renderDialog();
  await waitFor(() => expect(nameField().value).toBe("Trains (2)"));

  await user.click(worlds());
  await user.clear(nameField());
  await user.type(nameField(), "  Testing  {Enter}");

  expect(backend.argsOf("instance_duplicate")).toEqual([
    { instance: "trains", name: "Testing", worlds: false },
  ]);
});

test("says so when the instance has no worlds and asks for none", async () => {
  const { user, backend } = renderDialog({
    instance_duplicate_offer: { ...OFFER, worldsSize: 0 },
  });

  expect(await screen.findByText("This instance has none")).toBeTruthy();
  expect(worlds().getAttribute("aria-checked")).toBe("false");
  expect(worlds().hasAttribute("disabled")).toBe(true);

  await user.click(duplicateButton());

  expect(backend.argsOf("instance_duplicate")).toEqual([
    { instance: "trains", name: "Trains (2)", worlds: false },
  ]);
});

test("leaves the name to Rust when the offer could not be read", async () => {
  const { user, backend } = renderDialog({
    instance_duplicate_offer: fails({ kind: "disk", message: "Unreadable." }),
  });
  expect(document.querySelector("[data-slot=skeleton]")).toBeTruthy();
  await waitFor(() =>
    expect(document.querySelector("[data-slot=skeleton]")).toBeNull(),
  );
  expect(backend.argsOf("instance_duplicate_offer")).toHaveLength(1);
  expect(nameField().value).toBe("");

  await user.click(duplicateButton());

  expect(backend.argsOf("instance_duplicate")).toEqual([
    { instance: "trains", name: "", worlds: true },
  ]);
});

test("tells a copy that failed, and keeps quiet about one the player stopped", async () => {
  const refused = { kind: "in-progress", message: "The launcher is busy." };
  const first = renderDialog({ instance_duplicate: fails(refused) });
  await first.user.click(duplicateButton());

  await waitFor(() => expect(showFailure).toHaveBeenCalledWith(refused));
  first.unmount();
  vi.mocked(showFailure).mockReset();

  const stopped = { kind: "cancelled", message: "The install was cancelled." };
  const second = renderDialog({ instance_duplicate: fails(stopped) });
  await second.user.click(duplicateButton());

  await waitFor(() =>
    expect(second.backend.argsOf("instance_duplicate")).toHaveLength(1),
  );
  await Promise.resolve();
  expect(showFailure).not.toHaveBeenCalled();
  expect(showSaved).not.toHaveBeenCalled();
});
