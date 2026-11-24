import { describe, expect, test } from "vitest";
import type { SignInStep } from "./auth";
import {
  furthestStep,
  loadingLine,
  loadingPercent,
  type LoadingStep,
} from "./loading";

const IN_ORDER: LoadingStep[] = [
  "microsoft",
  "xbox-live",
  "xsts",
  "minecraft",
  "profile",
  "membership",
  "modpack",
];

const SIGN_IN: SignInStep[] = [
  "microsoft",
  "xbox-live",
  "xsts",
  "minecraft",
  "profile",
];

describe("loadingLine", () => {
  test.each(SIGN_IN)("says signing in while %s is asked", (step) => {
    expect(loadingLine(step)).toBe("Signing in");
  });

  test("says loading resources once the player is known", () => {
    expect(loadingLine("membership")).toBe("Loading resources");
    expect(loadingLine("modpack")).toBe("Loading resources");
  });
});

describe("loadingPercent", () => {
  test("grows with every step and ends full", () => {
    const shares = IN_ORDER.map(loadingPercent);

    expect(shares).toEqual([...shares].sort((one, other) => one - other));
    expect(new Set(shares).size).toBe(IN_ORDER.length);
    expect(shares[0]).toBe(14);
    expect(shares[shares.length - 1]).toBe(100);
  });
});

describe("furthestStep", () => {
  test("moves on to a later step and never back to an earlier one", () => {
    expect(furthestStep("xbox-live", "minecraft")).toBe("minecraft");
    expect(furthestStep("minecraft", "xbox-live")).toBe("minecraft");
    expect(furthestStep("profile", "profile")).toBe("profile");
  });

  test("keeps the step that is known when the other one is missing", () => {
    expect(furthestStep(null, "xsts")).toBe("xsts");
    expect(furthestStep("xsts", null)).toBe("xsts");
    expect(furthestStep(null, null)).toBeNull();
  });
});
