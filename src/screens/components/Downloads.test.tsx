import { screen, within } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import type { Downloads as DownloadsView } from "@/hooks/use-downloads";
import type { ActiveDownload, DownloadEntry } from "@/lib/downloads";
import { renderWith } from "@/test/render";
import { Downloads } from "./Downloads";

const MB = 1024 * 1024;

const RUNNING: ActiveDownload = {
  key: "run-cogs",
  instance: "cogs",
  kind: "mod",
  name: "Sodium",
  iconUrl: null,
  detail: "Update · sodium-0.6.0.jar",
  queued: false,
  progress: {
    label: "Downloading...",
    done: 4 * MB,
    total: 10 * MB,
    filesDone: 1,
    filesTotal: 3,
  },
  cancellable: true,
};

const WAITING: ActiveDownload = {
  ...RUNNING,
  key: "pending-2",
  name: "Jade",
  queued: true,
  cancellable: false,
};

function ended(id: number, name: string): DownloadEntry {
  return {
    id,
    status: id === 2 ? "failed" : "completed",
    failure: null,
    finishedAt: 1_795_000_000 + id,
    kind: "mod",
    action: "install",
    name,
    file: `${name.toLowerCase()}.jar`,
    iconUrl: null,
  };
}

function renderDownloads(change: Partial<DownloadsView> = {}) {
  const onShowAll = vi.fn();
  const downloads: DownloadsView = {
    active: [],
    history: [],
    loading: false,
    failed: false,
    error: null,
    retry: vi.fn(),
    forget: vi.fn(),
    cancel: vi.fn(),
    ...change,
  };
  const rendered = renderWith(
    <Downloads downloads={downloads} onShowAll={onShowAll} />,
  );
  return { ...rendered, downloads, onShowAll };
}

async function opened(setup: ReturnType<typeof renderDownloads>) {
  await setup.user.click(screen.getByRole("button", { name: /^Downloads/ }));
  return screen.getByRole("dialog", { name: "Downloads" });
}

describe("Downloads", () => {
  test("is a plain button while nothing downloads and says so when opened", async () => {
    const setup = renderDownloads();
    expect(screen.getByRole("button", { name: "Downloads" })).toBeTruthy();

    const panel = await opened(setup);

    expect(within(panel).getByText("Nothing is downloading")).toBeTruthy();
    expect(within(panel).getByText("No downloads yet")).toBeTruthy();
  });

  test("names what runs and what waits on the button itself", () => {
    renderDownloads({ active: [WAITING, RUNNING] });

    expect(
      screen.getByRole("button", {
        name: "Downloads, 1 running, 1 waiting, 40%",
      }),
    ).toBeTruthy();
  });

  test("shows the download that runs with how far it is, and cancels it for its instance", async () => {
    const setup = renderDownloads({ active: [WAITING, RUNNING] });

    const panel = await opened(setup);

    expect(within(panel).getByText("Sodium")).toBeTruthy();
    expect(within(panel).queryByText("Jade")).toBeNull();
    expect(within(panel).getByText("Update · sodium-0.6.0.jar")).toBeTruthy();
    expect(within(panel).getByText("Downloading...")).toBeTruthy();
    expect(within(panel).getByText("1 of 3 files · 4 of 10 MB")).toBeTruthy();
    await setup.user.click(
      within(panel).getByRole("button", { name: "Cancel" }),
    );

    expect(setup.downloads.cancel).toHaveBeenCalledExactlyOnceWith("cogs");
  });

  test("offers no Cancel for a run that cannot be cancelled", async () => {
    const setup = renderDownloads({
      active: [{ ...RUNNING, cancellable: false }],
    });

    const panel = await opened(setup);

    expect(within(panel).getByText("Sodium")).toBeTruthy();
    expect(within(panel).queryByRole("button", { name: "Cancel" })).toBeNull();
  });

  test("lists the three downloads that ended last, each with what was done and how it ended", async () => {
    const setup = renderDownloads({
      history: [
        ended(1, "Jade"),
        ended(2, "Create"),
        ended(3, "Iris"),
        ended(4, "Lithium"),
      ],
    });

    const panel = await opened(setup);

    const rows = within(panel).getAllByRole("listitem");
    expect(rows.map((row) => row.textContent)).toEqual([
      "JadeInstall · jade.jarCompleted",
      "CreateInstall · create.jarFailed",
      "IrisInstall · iris.jarCompleted",
    ]);
    expect(within(panel).queryByText("No downloads yet")).toBeNull();
  });

  test("closes and goes to the Downloads page on Show all downloads", async () => {
    const setup = renderDownloads();
    const panel = await opened(setup);

    await setup.user.click(
      within(panel).getByRole("button", { name: /Show all downloads/ }),
    );

    expect(setup.onShowAll).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
