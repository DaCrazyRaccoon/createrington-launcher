import { screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { CustomInstance } from "@/pages/library/hooks/use-custom-instance";
import { renderWith } from "@/test/render";
import { CustomTab } from "./CustomTab";

function customWith(more: Partial<CustomInstance> = {}): CustomInstance {
  return {
    name: "",
    gameName: "Minecraft 1.21.1",
    minecraftVersion: "1.21.1",
    minecraftVersions: ["1.21.1", "1.20.1"],
    minecraftVersionsFailed: false,
    loader: null,
    loaderVersion: null,
    loaderVersions: null,
    loaderVersionsFailed: false,
    ready: true,
    creating: false,
    failure: null,
    setName: vi.fn(),
    setMinecraftVersion: vi.fn(),
    setLoader: vi.fn(),
    setLoaderVersion: vi.fn(),
    retryVersions: vi.fn(),
    create: vi.fn(),
    dismissFailure: vi.fn(),
    ...more,
  };
}

function renderTab(custom: CustomInstance) {
  const rendered = renderWith(
    <CustomTab custom={custom} onClose={() => undefined} />,
  );
  return { ...rendered, custom };
}

function choice(name: string): HTMLElement {
  return screen.getByRole("combobox", { name });
}

describe("CustomTab", () => {
  test("offers the game as the name until one is typed, and creates on Enter", async () => {
    const { user, custom } = renderTab(customWith());
    const name = screen.getByRole("textbox", { name: "Name" });

    expect(name.getAttribute("placeholder")).toBe("Minecraft 1.21.1");

    await user.type(name, "M{Enter}");

    expect(custom.setName).toHaveBeenCalledWith("M");
    expect(custom.create).toHaveBeenCalledTimes(1);
  });

  test("shows the picked game and keeps the loader version closed without a loader", () => {
    renderTab(customWith());

    expect(choice("Minecraft version").textContent).toBe("1.21.1");
    expect(choice("Loader").textContent).toBe("None");
    expect(choice("Loader version").textContent).toBe("None");
    expect(choice("Loader version")).toHaveProperty("disabled", true);
  });

  test("says that a loader's versions are on their way, then shows the one taken", () => {
    const loading = renderTab(customWith({ loader: "neoforge", ready: false }));
    expect(choice("Loader").textContent).toBe("NeoForge");
    expect(choice("Loader version").textContent).toBe("Loading");
    expect(screen.getByRole("button", { name: "Create" })).toHaveProperty(
      "disabled",
      true,
    );
    loading.unmount();

    renderTab(
      customWith({
        loader: "neoforge",
        loaderVersion: "21.1.264",
        loaderVersions: [{ version: "21.1.264", stable: true }],
      }),
    );
    expect(choice("Loader version").textContent).toBe("21.1.264");
    expect(choice("Loader version")).toHaveProperty("disabled", false);
  });

  test("says that a loader has no version for the game, or that the versions failed", async () => {
    const none = renderTab(
      customWith({ loader: "quilt", loaderVersions: [], ready: false }),
    );
    expect(choice("Loader version").textContent).toBe("Not available");
    expect(screen.queryByRole("alert")).toBeNull();
    none.unmount();

    const { user, custom } = renderTab(
      customWith({ loader: "quilt", loaderVersionsFailed: true, ready: false }),
    );
    expect(choice("Loader version").textContent).toBe("Not available");
    expect(screen.getByRole("alert").textContent).toBe(
      "The versions could not be read.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(custom.retryVersions).toHaveBeenCalledTimes(1);
  });

  test("shows a failed create before the versions that failed, to dismiss rather than retry", async () => {
    const { user, custom } = renderTab(
      customWith({
        failure: "The instance folder could not be made.",
        minecraftVersionsFailed: true,
      }),
    );

    expect(screen.getByRole("alert").textContent).toBe(
      "The instance folder could not be made.",
    );
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Dismiss" }));

    expect(custom.dismissFailure).toHaveBeenCalledTimes(1);
    expect(custom.retryVersions).not.toHaveBeenCalled();
  });
});
