import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Instance } from "@/lib/instances";
import type { ServerRow } from "@/lib/servers";
import { renderWith } from "@/test/render";
import { JoinServerDialog, type ServerPick } from "./JoinServerDialog";

function instanceNamed(id: string, name: string): Instance {
  return {
    id,
    name,
    origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
    createdAt: 0,
    project: null,
  };
}

const MAIN = instanceNamed("createrington", "Createrington");
const TEST = instanceNamed("test-pack", "Test pack");
const OTHER = instanceNamed("skyblock", "Skyblock");

const SERVER: ServerRow = {
  key: "play.example:25566",
  name: "Survival",
  address: "play.example:25566",
  icon: null,
  instances: ["test-pack", "removed", "createrington"],
  starred: false,
  status: {
    state: "online",
    online: 1,
    max: 20,
    players: [],
    favicon: null,
    motd: [],
    checkedAt: null,
  },
};

function renderDialog(purpose: ServerPick, server: ServerRow | null = SERVER) {
  const onPick = vi.fn();
  const onClose = vi.fn();
  const rendered = renderWith(
    <JoinServerDialog
      server={server}
      purpose={purpose}
      instances={[MAIN, OTHER, TEST]}
      onPick={onPick}
      onClose={onClose}
    />,
  );
  return { ...rendered, onPick, onClose };
}

describe("JoinServerDialog", () => {
  test("offers the instances the server is in, in the server's order, and no other", () => {
    renderDialog("join");

    const dialog = screen.getByRole("dialog", { name: "Join Survival" });
    expect(
      within(dialog)
        .getAllByRole("button")
        .map((button) => button.textContent)
        .filter((text) => text !== "Close"),
    ).toEqual(["Test pack", "Createrington"]);
    expect(
      within(dialog).getByText(
        "This server is in several instances. Choose the one to start.",
      ),
    ).toBeTruthy();
  });

  test("hands on the picked instance with the address of the server", async () => {
    const { user, onPick } = renderDialog("join");

    await user.click(screen.getByRole("button", { name: "Createrington" }));

    expect(onPick).toHaveBeenCalledExactlyOnceWith(
      "createrington",
      "play.example:25566",
    );
  });

  test("asks what the shortcut starts when the pick is for a shortcut", () => {
    renderDialog("shortcut");

    const dialog = screen.getByRole("dialog", { name: "Shortcut to Survival" });
    expect(
      within(dialog).getByText(
        "This server is in several instances. Choose the one the shortcut starts.",
      ),
    ).toBeTruthy();
  });

  test("closes on Escape without a pick, and shows nothing before a server is chosen", async () => {
    const { user, onPick, onClose, unmount } = renderDialog("join");

    await user.keyboard("{Escape}");

    expect(onClose).toHaveBeenCalledTimes(1);
    expect(onPick).not.toHaveBeenCalled();
    unmount();

    renderDialog("join", null);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
