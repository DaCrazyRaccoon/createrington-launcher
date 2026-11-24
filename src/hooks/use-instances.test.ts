import { act, waitFor } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { openInstanceFolder, type Instance } from "@/lib/instances";
import { fails, type Commands } from "@/test/backend";
import { renderHookWith } from "@/test/render";
import { useInstances } from "./use-instances";

const UNLISTED = {
  kind: "unknown",
  message: "The instances could not be loaded.",
};
const LOCKED = { kind: "disk", message: "The instances folder is locked." };
const GONE = {
  kind: "unknown-instance",
  message: "There is no such instance.",
};

function instance(id: string, name: string): Instance {
  return {
    id,
    name,
    origin: { source: "createrington", slug: id },
    createdAt: 1_792_764_922,
    project: null,
  };
}

const ALPHA = instance("alpha", "Alpha");
const BETA = instance("beta", "Beta");

function start(commands: Commands = {}, wanted = true) {
  const shown = { wanted };
  const rendered = renderHookWith(() => useInstances(shown.wanted), {
    instances_list: [BETA, ALPHA],
    view_opening_get: {
      last: { kind: "instance", id: "beta" },
      library: false,
    },
    ...commands,
  });
  return {
    ...rendered,
    want: () => {
      shown.wanted = true;
      rendered.rerender();
    },
  };
}

async function opened(commands: Commands = {}) {
  const rendered = start(commands);
  await waitFor(() => expect(rendered.result.current.picked).not.toBeNull());
  return rendered;
}

describe("useInstances at the start", () => {
  test("lists nothing until the instances are wanted", async () => {
    const { result, backend, want } = start({}, false);
    await act(async () => undefined);

    expect(backend.argsOf("instances_list")).toHaveLength(0);
    expect(result.current.picked).toBeNull();
    expect(result.current.failure).toBeNull();

    want();

    await waitFor(() => expect(result.current.picked).toEqual(BETA));
  });

  test("opens on the instance of the last run, with the Library where it was", async () => {
    const { result } = await opened();

    expect(result.current.picked).toEqual(BETA);
    expect(result.current.startsInLibrary).toBe(false);
    expect(result.current.failure).toBeNull();
  });

  test("opens on the Library with the first instance by name when the last one is gone", async () => {
    const { result } = await opened({
      view_opening_get: {
        last: { kind: "instance", id: "removed" },
        library: false,
      },
    });

    expect(result.current.picked).toEqual(ALPHA);
    expect(result.current.startsInLibrary).toBe(true);
  });

  test("opens on the Library when what the window last showed cannot be read", async () => {
    const { result } = await opened({ view_opening_get: fails(LOCKED) });

    expect(result.current.picked).toEqual(ALPHA);
    expect(result.current.startsInLibrary).toBe(true);
  });

  test("fails in its own words when no instance is listed", async () => {
    const { result } = start({ instances_list: [] });

    await waitFor(() => expect(result.current.failure).toEqual(UNLISTED));
    expect(result.current.picked).toBeNull();
  });

  test("fails in the launcher's words when the list cannot be read, and in its own for anything else", async () => {
    const refused = start({ instances_list: fails(LOCKED) });
    await waitFor(() => expect(refused.result.current.failure).toEqual(LOCKED));
    refused.unmount();

    const broken = start({
      instances_list: () => Promise.reject(new Error("no answer")),
    });
    await waitFor(() =>
      expect(broken.result.current.failure).toEqual(UNLISTED),
    );
  });

  test("starts over on retry and drops the failure", async () => {
    const { result, backend } = start({ instances_list: fails(LOCKED) });
    await waitFor(() => expect(result.current.failure).toEqual(LOCKED));

    backend.answer("instances_list", [BETA, ALPHA]);
    await act(() => result.current.retry());

    expect(result.current.failure).toBeNull();
    expect(result.current.picked).toEqual(BETA);
    expect(result.current.startsInLibrary).toBe(false);
  });
});

describe("useInstances after a change", () => {
  test("keeps the shown instance as it is when a reload finds it unchanged", async () => {
    const { result, backend } = await opened();
    const shown = result.current.picked;

    backend.answer("instances_list", [{ ...BETA }, ALPHA]);
    await act(() => result.current.reload());

    expect(result.current.picked).toBe(shown);
  });

  test("moves to the first instance by name when a reload no longer lists the shown one", async () => {
    const { result, backend } = await opened();

    backend.answer("instances_list", [instance("gamma", "Gamma"), ALPHA]);
    await act(() => result.current.reload());

    expect(result.current.picked).toEqual(ALPHA);
    expect(result.current.failure).toBeNull();
  });

  test("fails when a reload lists nothing or cannot list", async () => {
    const { result, backend } = await opened();

    backend.answer("instances_list", []);
    await act(() => result.current.reload());
    expect(result.current.failure).toEqual(UNLISTED);
    expect(result.current.picked).toBeNull();

    backend.answer("instances_list", fails(LOCKED));
    await act(() => result.current.reload());
    expect(result.current.failure).toEqual(LOCKED);
  });

  test("reloads when a command finds that an instance is gone", async () => {
    const { result, backend } = await opened({
      instance_folder_open: fails(GONE),
    });
    backend.answer("instances_list", [ALPHA]);

    await act(() => openInstanceFolder("beta").catch(() => undefined));

    await waitFor(() => expect(result.current.picked).toEqual(ALPHA));
    expect(backend.argsOf("instances_list")).toHaveLength(2);
  });

  test("takes over a new name of the shown instance on refresh, and keeps it when the list cannot be read", async () => {
    const { result, backend } = await opened();
    const renamed = { ...BETA, name: "Beta Reloaded" };

    backend.answer("instances_list", [renamed, ALPHA]);
    act(() => result.current.refresh());
    await waitFor(() => expect(result.current.picked).toEqual(renamed));

    backend.answer("instances_list", fails(LOCKED));
    act(() => result.current.refresh());
    await waitFor(() =>
      expect(backend.argsOf("instances_list")).toHaveLength(3),
    );
    await act(async () => undefined);

    expect(result.current.picked).toEqual(renamed);
    expect(result.current.failure).toBeNull();
  });
});

describe("useInstances picking", () => {
  test("shows the picked instance and answers it", async () => {
    const { result } = await opened();

    let answer: Instance | null = null;
    await act(async () => {
      answer = await result.current.pick("alpha");
    });

    expect(answer).toEqual(ALPHA);
    expect(result.current.picked).toEqual(ALPHA);
  });

  test("keeps the shown instance as it is when it is picked again unchanged, and takes its new name otherwise", async () => {
    const { result, backend } = await opened();
    const shown = result.current.picked;

    backend.answer("instances_list", [{ ...BETA }, ALPHA]);
    await act(() => result.current.pick("beta"));
    expect(result.current.picked).toBe(shown);

    const renamed = { ...BETA, name: "Beta 2" };
    backend.answer("instances_list", [renamed, ALPHA]);
    await act(() => result.current.pick("beta"));
    expect(result.current.picked).toEqual(renamed);
  });

  test("picks an instance that was made after the start", async () => {
    const { result, backend } = await opened();
    const made = instance("gamma", "Gamma");
    backend.answer("instances_list", [BETA, ALPHA, made]);

    await act(() => result.current.pick("gamma"));

    expect(result.current.picked).toEqual(made);
  });

  test("answers null and stays where it is for an instance that is not listed or a list that cannot be read", async () => {
    const { result, backend } = await opened();

    let answer: Instance | null = ALPHA;
    await act(async () => {
      answer = await result.current.pick("removed");
    });
    expect(answer).toBeNull();
    expect(result.current.picked).toEqual(BETA);

    backend.answer("instances_list", fails(LOCKED));
    answer = ALPHA;
    await act(async () => {
      answer = await result.current.pick("alpha");
    });
    expect(answer).toBeNull();
    expect(result.current.picked).toEqual(BETA);
    expect(result.current.failure).toBeNull();
  });
});
