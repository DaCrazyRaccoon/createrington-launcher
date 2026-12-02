import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { showFailure } from "@/components/toasts/show";
import type { InstanceState } from "@/hooks/use-instance";
import type { Navigation } from "@/hooks/use-navigation";
import type { Instance } from "@/lib/instances";
import type { OpenIntent } from "@/lib/main-action";
import type { FeaturedPack } from "@/lib/packs";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useInstanceOpening } from "./use-instance-opening";

vi.mock("@/components/toasts/show", () => ({ showFailure: vi.fn() }));

const SECOND: Instance = {
  id: "second",
  name: "Second",
  origin: { source: "createrington", slug: "second" },
  createdAt: 1_792_764_922,
  project: null,
};

const PACK: FeaturedPack = {
  slug: "second",
  name: "Second",
  summary: null,
  iconUrl: null,
  project: null,
  game: null,
  instance: null,
};

const UNREACHABLE = { kind: "app-unavailable", message: "No answer." };

interface Setup {
  page?: Navigation["page"];
  packAction?: string;
  busy?: boolean;
  stays?: boolean;
  settingsHeld?: boolean;
  optionsHeld?: boolean;
  opens?: boolean | "fails";
}

function start(setup: Setup = {}, commands: Commands = {}) {
  const go = vi.fn();
  const run = vi.fn();
  const refresh = vi.fn();
  const onSettingsLeft = vi.fn();
  const onOpenElsewhere = vi.fn<
    (instance: string, intent: OpenIntent) => Promise<boolean>
  >(() =>
    setup.opens === "fails"
      ? Promise.reject(UNREACHABLE)
      : Promise.resolve(setup.opens ?? true),
  );
  const state = {
    instance: { id: "first" },
    action: {
      action: setup.packAction ?? "play",
      busy: setup.busy ?? false,
      run,
    },
    library: { refresh },
    settings: { draft: { holds: () => setup.settingsHeld ?? false } },
    options: { draft: { holds: () => setup.optionsHeld ?? false } },
  } as unknown as InstanceState;
  const navigation = {
    page: setup.page ?? "library",
    go,
  } as unknown as Navigation;
  const { result, backend } = renderHookWith(
    () =>
      useInstanceOpening({
        state,
        navigation,
        stays: () => setup.stays ?? false,
        onOpenElsewhere,
        onSettingsLeft,
      }),
    commands,
  );
  return {
    opening: result.current,
    backend,
    go,
    run,
    refresh,
    onOpenElsewhere,
    onSettingsLeft,
  };
}

beforeEach(() => {
  vi.mocked(showFailure).mockReset();
});

describe("useInstanceOpening, opening an instance", () => {
  test("shows the overview of the open instance and runs it when that was asked", async () => {
    const { opening, go, run, onOpenElsewhere } = start();

    await opening.openInstance("first", "open");
    expect(go).toHaveBeenCalledWith("overview");
    expect(run).not.toHaveBeenCalled();

    await opening.openInstance("first", "run");
    expect(run).toHaveBeenCalledTimes(1);
    expect(onOpenElsewhere).not.toHaveBeenCalled();
  });

  test("an install intent runs only an instance that still has to be installed", async () => {
    const installed = start({ packAction: "play" });
    await installed.opening.openInstance("first", "install");
    expect(installed.run).not.toHaveBeenCalled();

    const missing = start({ packAction: "install" });
    await missing.opening.openInstance("first", "install");
    expect(missing.run).toHaveBeenCalledTimes(1);
  });

  test("does not run an instance that is busy", async () => {
    const { opening, go, run } = start({ busy: true });

    await opening.openInstance("first", "run");

    expect(go).toHaveBeenCalledWith("overview");
    expect(run).not.toHaveBeenCalled();
  });

  test("hands another instance on with the intent and shows its overview once it is open", async () => {
    const { opening, go, run, onOpenElsewhere } = start();

    await opening.openInstance("second", "run");

    expect(onOpenElsewhere).toHaveBeenCalledWith("second", "run");
    expect(go).toHaveBeenCalledWith("overview");
    expect(run).not.toHaveBeenCalled();
  });

  test("stays on the page and reads the library again when the other instance did not open", async () => {
    const { opening, go, refresh } = start({ opens: false });

    await opening.openInstance("second", "open");

    expect(go).not.toHaveBeenCalled();
    expect(refresh).toHaveBeenCalledTimes(1);
  });

  test("opens nothing while a form holds unsaved changes", async () => {
    const { opening, go, onOpenElsewhere } = start({ stays: true });

    await opening.openInstance("first", "run");
    await opening.openInstance("second", "open");

    expect(go).not.toHaveBeenCalled();
    expect(onOpenElsewhere).not.toHaveBeenCalled();
  });
});

describe("useInstanceOpening, opening the options of an instance", () => {
  test("leaves Settings and shows the Options of the open instance", () => {
    const { opening, go, onSettingsLeft, onOpenElsewhere } = start();

    opening.openOptions("first");

    expect(onSettingsLeft).toHaveBeenCalledTimes(1);
    expect(go).toHaveBeenCalledWith("options");
    expect(onOpenElsewhere).not.toHaveBeenCalled();
  });

  test("stays in Settings while its form holds unsaved changes", () => {
    const { opening, go, onSettingsLeft } = start({ settingsHeld: true });

    opening.openOptions("first");

    expect(onSettingsLeft).not.toHaveBeenCalled();
    expect(go).not.toHaveBeenCalled();
  });

  test("opens another instance on its Options", async () => {
    const { opening, go, onOpenElsewhere } = start();

    opening.openOptions("second");

    expect(onOpenElsewhere).toHaveBeenCalledWith("second", "open");
    await waitFor(() => expect(go).toHaveBeenCalledWith("options"));
  });

  test("does not leave Options for another instance while its form holds unsaved changes", () => {
    const { opening, onOpenElsewhere, onSettingsLeft } = start({
      page: "options",
      optionsHeld: true,
    });

    opening.openOptions("second");

    expect(onSettingsLeft).toHaveBeenCalledTimes(1);
    expect(onOpenElsewhere).not.toHaveBeenCalled();
  });

  test("reads the library again when the other instance did not open, and says why when opening failed", async () => {
    const closed = start({ opens: false });
    closed.opening.openOptions("second");
    await waitFor(() => expect(closed.refresh).toHaveBeenCalledTimes(1));
    expect(closed.go).not.toHaveBeenCalled();

    const failed = start({ opens: "fails" });
    failed.opening.openOptions("second");
    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(UNREACHABLE));
  });
});

describe("useInstanceOpening, packs and imports", () => {
  test("installs a featured pack into the instance the launcher made for it", async () => {
    const { opening, onOpenElsewhere, backend } = start(
      {},
      {
        instance_of_pack: SECOND,
      },
    );

    await opening.installPack(PACK);

    expect(backend.argsOf("instance_of_pack")).toEqual([
      { slug: "second", name: "Second", project: null },
    ]);
    expect(onOpenElsewhere).toHaveBeenCalledWith("second", "install");
  });

  test("reads the library again and hands on the failure when no instance could be made for a pack", async () => {
    const { opening, refresh, onOpenElsewhere } = start(
      {},
      {
        instance_of_pack: fails(UNREACHABLE),
      },
    );

    await expect(opening.installPack(PACK)).rejects.toEqual(UNREACHABLE);

    expect(refresh).toHaveBeenCalledTimes(1);
    expect(onOpenElsewhere).not.toHaveBeenCalled();
  });

  test("an import into a pack that is not installed opens it to install, and copies nothing yet", async () => {
    const { opening, onOpenElsewhere, backend } = start();

    await opening.imported({ instance: SECOND, installs: true });

    expect(onOpenElsewhere).toHaveBeenCalledWith("second", "install");
    expect(backend.argsOf("import_carry")).toHaveLength(0);
  });

  test("an import into an installed instance copies the files now and opens it", async () => {
    const { opening, onOpenElsewhere, backend } = start(
      {},
      {
        import_carry: null,
      },
    );

    await opening.imported({ instance: SECOND, installs: false });

    expect(onOpenElsewhere).toHaveBeenCalledWith("second", "open");
    await waitFor(() =>
      expect(backend.argsOf("import_carry")).toEqual([{ instance: "second" }]),
    );
  });

  test("says why the files of an import could not be copied, and still opens the instance", async () => {
    const { opening, onOpenElsewhere } = start(
      {},
      {
        import_carry: fails(UNREACHABLE),
      },
    );

    await opening.imported({ instance: SECOND, installs: false });

    await waitFor(() => expect(showFailure).toHaveBeenCalledWith(UNREACHABLE));
    expect(onOpenElsewhere).toHaveBeenCalledWith("second", "open");
  });
});
