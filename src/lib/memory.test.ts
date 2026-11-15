import { describe, expect, test } from "vitest";
import { gigabytes } from "./memory";

describe("gigabytes", () => {
  test("prints whole gigabytes without a decimal", () => {
    expect(gigabytes(8192)).toBe("8 GB");
    expect(gigabytes(2048)).toBe("2 GB");
  });

  test("rounds what is between two to a tenth", () => {
    expect(gigabytes(2560)).toBe("2.5 GB");
    expect(gigabytes(6000)).toBe("5.9 GB");
  });
});
