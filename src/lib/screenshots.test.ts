import { beforeEach, describe, expect, test, vi } from "vitest";
import { onInstanceGone } from "./instances";
import { invoke } from "./invoke";
import {
  captureName,
  copyScreenshot,
  deleteScreenshot,
  listScreenshots,
  openScreenshotsFolder,
  revealScreenshot,
  saveScreenshot,
} from "./screenshots";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const GONE = {
  kind: "unknown-instance",
  message: "There is no such instance.",
};

const FOR_AN_INSTANCE: [string, () => Promise<unknown>, object][] = [
  ["screenshots_list", () => listScreenshots("first"), {}],
  [
    "screenshot_delete",
    () => deleteScreenshot("first", "a.png"),
    { name: "a.png" },
  ],
  [
    "screenshot_copy",
    () => copyScreenshot("first", "a.png"),
    { name: "a.png" },
  ],
  [
    "screenshot_reveal",
    () => revealScreenshot("first", "a.png"),
    { name: "a.png" },
  ],
  ["screenshots_folder_open", () => openScreenshotsFolder("first"), {}],
  [
    "screenshot_save",
    () => saveScreenshot("first", "heli", "data:image/png;base64,AAAA"),
    { name: "heli", image: "AAAA" },
  ],
];

beforeEach(() => {
  vi.mocked(invoke).mockReset();
});

test("captureName joins the subject with the local time the way the game names a shot", () => {
  const at = new Date(2026, 9, 31, 0, 7, 9);
  expect(captureName("heli", at)).toBe("heli 2026-10-31_00.07.09");
});

describe("a screenshot command of an instance", () => {
  test.each(FOR_AN_INSTANCE)(
    "%s names its instance",
    async (command, call, args) => {
      vi.mocked(invoke).mockResolvedValue(null);

      await call();

      expect(invoke).toHaveBeenCalledWith(command, {
        ...args,
        instance: "first",
      });
    },
  );

  test.each(FOR_AN_INSTANCE)(
    "%s says so when the instance is gone",
    async (_command, call) => {
      vi.mocked(invoke).mockRejectedValue(GONE);
      const gone: string[] = [];
      const stop = onInstanceGone((instance) => gone.push(instance));

      await expect(call()).rejects.toBe(GONE);
      stop();

      expect(gone).toEqual(["first"]);
    },
  );
});
