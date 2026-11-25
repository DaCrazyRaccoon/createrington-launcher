import { afterEach, beforeEach, vi, type MockInstance } from "vitest";

export function sizeEveryElement(width: number, height: number): void {
  let spies: MockInstance[] = [];
  beforeEach(() => {
    spies = [
      vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(width),
      vi
        .spyOn(Element.prototype, "clientHeight", "get")
        .mockReturnValue(height),
    ];
  });
  afterEach(() => {
    spies.forEach((spy) => spy.mockRestore());
  });
}
