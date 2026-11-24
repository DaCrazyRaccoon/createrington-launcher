import { describe, expect, test, vi } from "vitest";
import { askedInvoke } from "@/test/asked";
import {
  channelName,
  launcherCrashText,
  reportNoPage,
  reportPage,
} from "./launcher";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const { asked, commands, settled } = askedInvoke();

describe("reporting the page", () => {
  test("reports reach the launcher one at a time, in the order they were made", async () => {
    const first = reportPage("a", "overview");
    const left = reportNoPage();
    const second = reportPage("a", "contents");
    await settled();
    expect(commands()).toEqual(["presence_page"]);
    expect(asked[0].args).toEqual({ instance: "a", page: "overview" });

    asked[0].answer();
    await first;
    await settled();
    expect(commands()).toEqual(["presence_page", "presence_leave"]);

    asked[1].answer();
    await left;
    await settled();
    expect(commands()).toEqual([
      "presence_page",
      "presence_leave",
      "presence_page",
    ]);
    expect(asked[2].args).toEqual({ instance: "a", page: "contents" });

    asked[2].answer();
    await second;
  });

  test("a page of the Library is reported without an instance", async () => {
    const library = reportPage(null, "library");
    await settled();
    expect(asked[0].args).toEqual({ instance: null, page: "library" });

    asked[0].answer();
    await library;
  });

  test("a report that fails does not hold up the next one", async () => {
    const failed = reportPage("gone", "overview");
    const next = reportNoPage();
    await settled();

    asked[0].refuse({ kind: "unknown-instance", message: "gone" });
    await expect(failed).rejects.toEqual({
      kind: "unknown-instance",
      message: "gone",
    });
    await settled();
    expect(commands()).toEqual(["presence_page", "presence_leave"]);

    asked[1].answer();
    await next;
  });
});

describe("launcherCrashText", () => {
  test("names one crash as the last run and counts several", () => {
    expect(launcherCrashText(1)).toBe(
      "The launcher closed unexpectedly last time.",
    );
    expect(launcherCrashText(3)).toBe(
      "The launcher closed unexpectedly 3 times.",
    );
  });
});

describe("channelName", () => {
  test("shows staging as preview and the other channels by their own name", () => {
    expect(channelName("staging")).toBe("preview");
    expect(channelName("dev")).toBe("dev");
    expect(channelName("production")).toBe("production");
  });
});
