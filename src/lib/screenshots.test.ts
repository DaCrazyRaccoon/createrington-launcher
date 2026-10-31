import { expect, test } from "vitest";
import { captureName } from "./screenshots";

test("captureName joins the subject with the local time the way the game names a shot", () => {
  const at = new Date(2026, 9, 31, 0, 7, 9);
  expect(captureName("heli", at)).toBe("heli 2026-10-31_00.07.09");
});
