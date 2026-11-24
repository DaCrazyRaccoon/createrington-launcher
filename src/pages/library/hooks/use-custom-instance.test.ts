import { act, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { LoaderVersion } from "@/lib/custom";
import type { Instance } from "@/lib/instances";
import { deferred, fails, type Args, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useCustomInstance } from "./use-custom-instance";

const VERSIONS: Record<string, LoaderVersion[]> = {
  "neoforge 1.21.1": [
    { version: "21.1.264", stable: true },
    { version: "21.1.249", stable: true },
  ],
  "neoforge 1.20.1": [{ version: "47.1.106", stable: true }],
  "fabric 1.21.1": [{ version: "0.16.14", stable: true }],
};

const MINE: Instance = {
  id: "mine",
  name: "Mine",
  origin: { source: "custom", minecraftVersion: "1.21.1", loader: null },
  createdAt: 0,
  project: null,
};

const OFFLINE = { kind: "network", message: "Offline." };

function loaderVersions({ loader, minecraftVersion }: Args): LoaderVersion[] {
  return VERSIONS[`${String(loader)} ${String(minecraftVersion)}`] ?? [];
}

function start(commands: Commands = {}) {
  const onCreated = vi.fn(() => Promise.resolve());
  const hook = renderHookWith(() => useCustomInstance(true, onCreated), {
    minecraft_versions: ["1.21.1", "1.20.1"],
    loader_versions: loaderVersions,
    ...commands,
  });
  return { ...hook, onCreated };
}

async function listed(commands: Commands = {}) {
  const hook = start(commands);
  await waitFor(() =>
    expect(hook.result.current.minecraftVersions).not.toBeNull(),
  );
  return hook;
}

describe("useCustomInstance", () => {
  test("asks nothing until the Custom tab is open, then starts on the newest Minecraft without a loader", async () => {
    const shown = { active: false };
    const { result, rerender, backend } = renderHookWith(
      () => useCustomInstance(shown.active, () => Promise.resolve()),
      { minecraft_versions: ["1.21.1", "1.20.1"] },
    );
    expect(result.current.ready).toBe(false);
    expect(result.current.gameName).toBe("");
    expect(backend.argsOf("minecraft_versions")).toEqual([]);

    shown.active = true;
    rerender();

    await waitFor(() => expect(result.current.minecraftVersion).toBe("1.21.1"));
    expect(result.current.loader).toBeNull();
    expect(result.current.gameName).toBe("Minecraft 1.21.1");
    expect(result.current.ready).toBe(true);
  });

  test("a loader is not ready until its versions are in, and starts on the first of them", async () => {
    const versions = deferred<LoaderVersion[]>();
    const { result } = await listed({
      loader_versions: () => versions.promise,
    });

    act(() => result.current.setLoader("neoforge"));
    expect(result.current.loaderVersions).toBeNull();
    expect(result.current.ready).toBe(false);

    await act(async () => versions.resolve(VERSIONS["neoforge 1.21.1"]));

    expect(result.current.loaderVersion).toBe("21.1.264");
    expect(result.current.gameName).toBe(
      "Minecraft 1.21.1 with NeoForge 21.1.264",
    );
    expect(result.current.ready).toBe(true);
  });

  test("another Minecraft version brings its own loader versions and forgets the picked one", async () => {
    const { result, backend } = await listed();
    act(() => result.current.setLoader("neoforge"));
    await waitFor(() => expect(result.current.loaderVersion).toBe("21.1.264"));
    act(() => result.current.setLoaderVersion("21.1.249"));
    expect(result.current.loaderVersion).toBe("21.1.249");

    act(() => result.current.setMinecraftVersion("1.20.1"));
    expect(result.current.loaderVersions).toBeNull();
    await waitFor(() => expect(result.current.loaderVersion).toBe("47.1.106"));

    act(() => result.current.setMinecraftVersion("1.21.1"));

    expect(result.current.loaderVersion).toBe("21.1.264");
    expect(backend.argsOf("loader_versions")).toEqual([
      { loader: "neoforge", minecraftVersion: "1.21.1" },
      { loader: "neoforge", minecraftVersion: "1.20.1" },
    ]);
  });

  test("says which loader's versions failed and asks for them again on retry", async () => {
    const { result, backend } = await listed({
      loader_versions: (args: Args) =>
        args.loader === "fabric"
          ? Promise.reject(OFFLINE)
          : loaderVersions(args),
    });

    act(() => result.current.setLoader("fabric"));
    await waitFor(() => expect(result.current.loaderVersionsFailed).toBe(true));
    expect(result.current.ready).toBe(false);

    act(() => result.current.setLoader("neoforge"));
    expect(result.current.loaderVersionsFailed).toBe(false);
    await waitFor(() => expect(result.current.ready).toBe(true));

    backend.answer("loader_versions", loaderVersions);
    act(() => result.current.setLoader("fabric"));
    expect(result.current.loaderVersionsFailed).toBe(true);
    act(() => result.current.retryVersions());

    await waitFor(() => expect(result.current.loaderVersion).toBe("0.16.14"));
    expect(result.current.loaderVersionsFailed).toBe(false);
  });

  test("lists the Minecraft versions again on retry after they failed", async () => {
    const { result, backend } = start({ minecraft_versions: fails(OFFLINE) });
    await waitFor(() =>
      expect(result.current.minecraftVersionsFailed).toBe(true),
    );
    expect(result.current.ready).toBe(false);
    expect(backend.argsOf("minecraft_versions")).toHaveLength(1);

    backend.answer("minecraft_versions", ["1.21.1"]);
    act(() => result.current.retryVersions());

    await waitFor(() => expect(result.current.minecraftVersion).toBe("1.21.1"));
    expect(result.current.minecraftVersionsFailed).toBe(false);
  });

  test("creates the instance with its name, game and loader, once, and hands it on", async () => {
    const made = deferred<Instance>();
    const { result, backend, onCreated } = await listed({
      instance_create_custom: () => made.promise,
    });
    act(() => result.current.setName("Mine"));
    act(() => result.current.setLoader("neoforge"));
    await waitFor(() => expect(result.current.ready).toBe(true));

    act(() => result.current.create());
    expect(result.current.creating).toBe(true);
    expect(result.current.ready).toBe(false);
    act(() => result.current.create());

    await act(async () => made.resolve(MINE));

    expect(result.current.creating).toBe(false);
    expect(onCreated).toHaveBeenCalledWith(MINE);
    expect(backend.argsOf("instance_create_custom")).toEqual([
      { name: "Mine", minecraftVersion: "1.21.1", loader: "neoforge-21.1.264" },
    ]);
  });

  test("a loader taken back leaves plain Minecraft to create", async () => {
    const { result, backend, onCreated } = await listed({
      instance_create_custom: MINE,
    });
    act(() => result.current.setLoader("neoforge"));
    await waitFor(() => expect(result.current.loaderVersion).toBe("21.1.264"));

    act(() => result.current.setLoader(null));
    expect(result.current.loaderVersion).toBeNull();
    expect(result.current.gameName).toBe("Minecraft 1.21.1");
    act(() => result.current.create());

    await waitFor(() => expect(onCreated).toHaveBeenCalledWith(MINE));
    expect(backend.argsOf("instance_create_custom")).toEqual([
      { name: "", minecraftVersion: "1.21.1", loader: null },
    ]);
  });
});
