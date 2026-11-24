import { listen } from "@tauri-apps/api/event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import { askedInvoke } from "@/test/asked";
import { onInstallStatus, type InstallStatus } from "./install";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));
vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const { asked, settled } = askedInvoke();

type Handler = (event: { payload: unknown }) => void;

let tell: Handler = () => undefined;
const unlisten = vi.fn();

function status(step: InstallStatus["step"]): InstallStatus {
  return {
    running: true,
    step,
    waiting: null,
    cancellable: true,
    progress: { done: 0, total: 0, filesDone: 0, filesTotal: 0 },
  };
}

beforeEach(() => {
  unlisten.mockReset();
  vi.mocked(listen)
    .mockReset()
    .mockImplementation((_, handler) => {
      tell = handler as Handler;
      return Promise.resolve(unlisten);
    });
});

describe("onInstallStatus", () => {
  test("starts from the status the launcher answers for its instance", async () => {
    const heard: InstallStatus[] = [];
    const stop = onInstallStatus("a", (now) => heard.push(now));
    await settled();

    expect(vi.mocked(listen).mock.calls[0][0]).toBe("install-status");
    expect(asked[0].command).toBe("install_status");
    expect(asked[0].args).toEqual({ instance: "a" });
    asked[0].answer(status("verify"));
    await settled();

    expect(heard).toEqual([status("verify")]);
    stop();
  });

  test("hears the statuses of its own instance and none of another", async () => {
    const heard: InstallStatus[] = [];
    const stop = onInstallStatus("a", (now) => heard.push(now));
    await settled();
    asked[0].answer(status("verify"));
    await settled();

    tell({ payload: { instance: "b", status: status("java") } });
    tell({ payload: { instance: "a", status: status("pack") } });

    expect(heard).toEqual([status("verify"), status("pack")]);
    stop();
  });

  test("a status of another instance told first does not hide the first answer", async () => {
    const heard: InstallStatus[] = [];
    const stop = onInstallStatus("a", (now) => heard.push(now));
    await settled();

    tell({ payload: { instance: "b", status: status("java") } });
    asked[0].answer(status("verify"));
    await settled();

    expect(heard).toEqual([status("verify")]);
    stop();
  });

  test("a status of its own instance told first is kept over the older answer", async () => {
    const heard: InstallStatus[] = [];
    const stop = onInstallStatus("a", (now) => heard.push(now));
    await settled();

    tell({ payload: { instance: "a", status: status("pack") } });
    asked[0].answer(status("verify"));
    await settled();

    expect(heard).toEqual([status("pack")]);
    stop();
  });

  test("hears nothing more once it is stopped", async () => {
    const heard: InstallStatus[] = [];
    const stop = onInstallStatus("a", (now) => heard.push(now));
    await settled();
    asked[0].answer(status("verify"));
    await settled();

    stop();
    tell({ payload: { instance: "a", status: status("pack") } });

    expect(heard).toEqual([status("verify")]);
    expect(unlisten).toHaveBeenCalledTimes(1);
  });
});
