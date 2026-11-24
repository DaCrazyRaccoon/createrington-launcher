import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Downloads } from "@/hooks/use-downloads";
import { InstanceContext, type InstanceState } from "@/hooks/use-instance";
import type { ActiveDownload, DownloadEntry } from "@/lib/downloads";
import { renderWith } from "@/test/render";
import { sizeEveryElement } from "@/test/sized";
import { DownloadsPage } from "./DownloadsPage";

const RUNNING: ActiveDownload = {
  key: "run-createrington",
  instance: "createrington",
  kind: "modpack",
  name: "Createrington",
  iconUrl: null,
  detail: "Update · Createrington-1.3.4.zip",
  queued: false,
  progress: {
    label: "Downloading...",
    done: 0,
    total: 0,
    filesDone: 12,
    filesTotal: 40,
  },
  cancellable: true,
};

const WAITING: ActiveDownload = {
  key: "pending-7",
  instance: "createrington",
  kind: "mod",
  name: "Jade",
  iconUrl: null,
  detail: "Install · jade-15.1.jar",
  queued: true,
  progress: {
    label: "Queued",
    done: 0,
    total: 0,
    filesDone: 0,
    filesTotal: 0,
  },
  cancellable: false,
};

const SODIUM: DownloadEntry = {
  id: 1,
  status: "completed",
  failure: null,
  finishedAt: 1_792_764_922,
  kind: "mod",
  action: "install",
  name: "Sodium",
  file: "sodium-0.6.0.jar",
  iconUrl: null,
};

const IRIS: DownloadEntry = {
  ...SODIUM,
  id: 2,
  status: "failed",
  failure: "disk-full",
  kind: "shader",
  action: "update",
  name: "Iris",
  file: "iris-1.8.jar",
};

const FAITHFUL: DownloadEntry = {
  ...SODIUM,
  id: 3,
  status: "interrupted",
  kind: "resourcepack",
  name: "Faithful",
  file: "faithful.zip",
};

function renderPage(more: Partial<Downloads> = {}) {
  const downloads: Downloads = {
    active: [],
    history: [SODIUM, IRIS, FAITHFUL],
    loading: false,
    failed: false,
    error: null,
    retry: vi.fn(),
    forget: vi.fn(),
    cancel: vi.fn(),
    ...more,
  };
  const state = { downloads } as unknown as InstanceState;
  const rendered = renderWith(
    <InstanceContext.Provider value={state}>
      <DownloadsPage notice={null} />
    </InstanceContext.Provider>,
  );
  return { ...rendered, downloads };
}

function rowOf(name: string): HTMLElement {
  const row = screen
    .getAllByRole("row")
    .find((one) => within(one).queryByText(name) !== null);
  if (!row) throw new Error(`no row of ${name}`);
  return row;
}

function countOf(tab: string): string | null {
  const label = screen.getByRole("tab", { name: new RegExp(`^${tab}`) });
  return label.textContent?.replace(tab, "") ?? null;
}

function isSelected(tab: string): boolean {
  const label = screen.getByRole("tab", { name: new RegExp(`^${tab}`) });
  return label.getAttribute("aria-selected") === "true";
}

sizeEveryElement(1000, 600);

describe("DownloadsPage, in progress", () => {
  test("opens on what is downloading, with the progress of a run and the place of a queued one", () => {
    renderPage({ active: [RUNNING, WAITING] });

    expect(isSelected("In progress")).toBe(true);
    expect(countOf("In progress")).toBe("2");
    const running = within(rowOf("Createrington"));
    expect(running.getByText("Update · Createrington-1.3.4.zip")).toBeTruthy();
    expect(running.getByText("Modpack")).toBeTruthy();
    expect(running.getByText("Downloading...")).toBeTruthy();
    expect(running.getByText("12 of 40 files")).toBeTruthy();
    expect(running.getByRole("progressbar")).toBeTruthy();
    const waiting = within(rowOf("Jade"));
    expect(waiting.getByText("Queued")).toBeTruthy();
    expect(waiting.queryByRole("progressbar")).toBeNull();
  });

  test("cancels the run of its instance, and offers no Cancel for a queued download", async () => {
    const { user, downloads } = renderPage({ active: [RUNNING, WAITING] });

    expect(
      within(rowOf("Jade")).queryByRole("button", { name: "Cancel" }),
    ).toBeNull();
    await user.click(
      within(rowOf("Createrington")).getByRole("button", { name: "Cancel" }),
    );

    expect(downloads.cancel).toHaveBeenCalledWith("createrington");
  });

  test("keeps Cancel disabled for a run that cannot be cancelled", () => {
    renderPage({ active: [{ ...RUNNING, cancellable: false }] });

    expect(
      within(rowOf("Createrington")).getByRole("button", { name: "Cancel" }),
    ).toHaveProperty("disabled", true);
  });

  test("opens on the finished downloads when nothing is downloading, and says so on the other tab", async () => {
    const { user } = renderPage();

    expect(isSelected("Completed")).toBe(true);
    expect(countOf("In progress")).toBe("0");

    await user.click(screen.getByRole("tab", { name: /^In progress/ }));

    expect(screen.getByText("Nothing is downloading")).toBeTruthy();
  });
});

describe("DownloadsPage, completed", () => {
  test("lists what finished with how it ended and why", () => {
    renderPage();

    expect(countOf("Completed")).toBe("3");
    const sodium = within(rowOf("Sodium"));
    expect(sodium.getByText("Install · sodium-0.6.0.jar")).toBeTruthy();
    expect(sodium.getByText("Mod")).toBeTruthy();
    expect(sodium.getByText("Completed")).toBeTruthy();
    const iris = within(rowOf("Iris"));
    expect(iris.getByText("Failed")).toBeTruthy();
    expect(iris.getByText("Disk full")).toBeTruthy();
    const faithful = within(rowOf("Faithful"));
    expect(faithful.getByText("Interrupted")).toBeTruthy();
    expect(faithful.getByText("Launcher was closed")).toBeTruthy();
  });

  test("holds the place of the downloads while they are read, without a count", () => {
    renderPage({ history: [], loading: true });

    expect(countOf("Completed")).toBe("");
    expect(screen.getByRole("table").getAttribute("aria-busy")).toBe("true");
    expect(screen.queryByText("No downloads yet")).toBeNull();
  });

  test("says that there are none yet", () => {
    renderPage({ history: [] });

    expect(screen.getByText("No downloads yet")).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
  });

  test("says in the words Rust gave that the downloads could not be read, and asks again", async () => {
    const { user, downloads } = renderPage({
      history: [],
      failed: true,
      error: { kind: "disk", message: "downloads.json is locked." },
    });

    expect(screen.getByRole("alert").textContent).toContain(
      "downloads.json is locked.",
    );

    await user.click(screen.getByRole("button", { name: "Try again" }));

    expect(downloads.retry).toHaveBeenCalledTimes(1);
  });

  test("forgets the ticked downloads from the bar, which goes with the selection", async () => {
    const { user, downloads } = renderPage();
    expect(screen.queryByRole("toolbar")).toBeNull();

    await user.click(screen.getByRole("checkbox", { name: "Select Sodium" }));
    await user.click(screen.getByRole("checkbox", { name: "Select Faithful" }));
    const bar = screen.getByRole("toolbar", { name: "Selected downloads" });
    expect(within(bar).getByText("2 selected")).toBeTruthy();

    await user.click(within(bar).getByRole("button", { name: "Delete" }));

    expect(downloads.forget).toHaveBeenCalledWith([1, 3]);
    expect(screen.queryByRole("toolbar")).toBeNull();
  });

  test("ticks every download at once, takes the ticks back, and clears them from the bar", async () => {
    const { user } = renderPage();
    const all = screen.getByRole("checkbox", { name: "Select all" });

    await user.click(screen.getByRole("checkbox", { name: "Select Iris" }));
    expect(all.getAttribute("aria-checked")).toBe("mixed");

    await user.click(all);
    expect(screen.getByText("3 selected")).toBeTruthy();
    expect(all.getAttribute("aria-checked")).toBe("true");

    await user.click(all);
    expect(screen.queryByRole("toolbar")).toBeNull();

    await user.click(all);
    await user.click(screen.getByRole("button", { name: "Clear selection" }));
    expect(screen.queryByRole("toolbar")).toBeNull();
    expect(all.getAttribute("aria-checked")).toBe("false");
  });

  test("forgets one download from its row and keeps the others ticked", async () => {
    const { user, downloads } = renderPage();
    await user.click(screen.getByRole("checkbox", { name: "Select Sodium" }));
    await user.click(screen.getByRole("checkbox", { name: "Select Iris" }));

    await user.click(
      within(rowOf("Iris")).getByRole("button", { name: "Delete" }),
    );

    expect(downloads.forget).toHaveBeenCalledWith([2]);
    expect(screen.getByText("1 selected")).toBeTruthy();
    expect(
      screen
        .getByRole("checkbox", { name: "Select Sodium" })
        .getAttribute("aria-checked"),
    ).toBe("true");
  });
});
