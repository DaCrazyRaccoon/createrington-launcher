import { beforeEach, describe, expect, test, vi } from "vitest";
import { toast } from "@createrington/ui";
import { invoke } from "@/lib/invoke";
import type { Finished } from "@/lib/mainAction";
import { setWantedNotices } from "@/lib/notices";
import {
  showFailure,
  showFinished,
  showUpdate,
} from "@/components/toasts/show";

vi.mock("@createrington/ui", () => ({
  toast: { custom: vi.fn(), dismiss: vi.fn() },
}));

vi.mock("@/lib/invoke", () => ({
  invoke: vi.fn(() => Promise.resolve()),
}));

vi.mock("@/components/toasts/failure-toast", () => ({
  FailureToast: (props: { message: string }) => props.message,
}));

vi.mock("@/components/toasts/finished-toast", () => ({
  FinishedToast: () => null,
}));

function shownMessage(): unknown {
  const [card] = vi.mocked(toast.custom).mock.lastCall ?? [];
  if (typeof card !== "function") return undefined;
  const element = card("") as { props: { message: string } };
  return element.props.message;
}

const EVERY_NOTICE = {
  finished: true,
  update: true,
  crash: true,
  failure: true,
};

function finished(purpose: Finished["purpose"]): Finished {
  return { purpose, version: "1.0.0", replaced: [] };
}

beforeEach(() => {
  vi.mocked(toast.custom).mockReset();
  vi.mocked(invoke).mockClear();
  setWantedNotices(EVERY_NOTICE);
});

describe("showFinished", () => {
  test("stays quiet for installs, updates and repairs once switched off", () => {
    setWantedNotices({ ...EVERY_NOTICE, finished: false });
    showFinished(finished("install"), "Createrington", () => undefined);
    showFinished(finished("update"), "Createrington", () => undefined);
    showFinished(finished("repair"), "Createrington", () => undefined);
    expect(toast.custom).not.toHaveBeenCalled();
  });

  test("still confirms a removal with finished installs switched off", () => {
    setWantedNotices({ ...EVERY_NOTICE, finished: false });
    showFinished(finished("remove"), "Createrington", () => undefined);
    expect(toast.custom).toHaveBeenCalledTimes(1);
  });
});

describe("showUpdate", () => {
  const notice = (key: string) => ({
    key,
    title: "Modpack update available",
    description: "Createrington 1.4.0",
    sentence: "Createrington 1.4.0 is available.",
  });

  test("announces an update once and asks for a desktop notification", () => {
    showUpdate(notice("pack:a:1.4.0"));
    showUpdate(notice("pack:a:1.4.0"));
    expect(toast.custom).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("notice_desktop", {
      notice: "update",
      body: "Createrington 1.4.0 is available.",
    });
  });

  test("shows neither a toast nor a desktop notification once switched off", () => {
    setWantedNotices({ ...EVERY_NOTICE, update: false });
    showUpdate(notice("pack:b:1.4.0"));
    expect(toast.custom).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();
  });
});

describe("showFailure", () => {
  test("shows the message of a typed failure", () => {
    showFailure({ kind: "folder", message: "Could not open the folder." });
    expect(toast.custom).toHaveBeenCalledTimes(1);
    expect(shownMessage()).toBe("Could not open the folder.");
  });

  test("falls back to a generic line for anything else", () => {
    showFailure(new Error("boom"));
    expect(shownMessage()).toBe("Something went wrong inside the launcher.");
  });

  test("shows a message handed over as text", () => {
    showFailure("The installer of the update did not start.");
    expect(shownMessage()).toBe("The installer of the update did not start.");
  });

  test("runs its action and closes itself", () => {
    const download = vi.fn();
    showFailure("The update could not be installed.", {
      label: "Download the installer",
      onClick: download,
    });
    const [card, options] = vi.mocked(toast.custom).mock.lastCall ?? [];
    if (typeof card !== "function") throw new Error("no card shown");
    const element = card("") as {
      props: { action: { label: string; onClick: () => void } };
    };
    expect(element.props.action.label).toBe("Download the installer");
    element.props.action.onClick();
    expect(download).toHaveBeenCalledTimes(1);
    expect(toast.dismiss).toHaveBeenCalledWith(options?.id);
  });

  test("gives every failure its own toast", () => {
    showFailure({ kind: "folder", message: "a" });
    showFailure({ kind: "folder", message: "b" });
    const ids = vi
      .mocked(toast.custom)
      .mock.calls.map(([, options]) => options?.id);
    expect(new Set(ids).size).toBe(2);
  });
});
