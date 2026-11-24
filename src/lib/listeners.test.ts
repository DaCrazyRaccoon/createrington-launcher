import { describe, expect, test, vi } from "vitest";
import { listenerSet } from "./listeners";

describe("listenerSet", () => {
  test("tells every listener, with the value it was told", () => {
    const gone = listenerSet<string>();
    const one = vi.fn();
    const other = vi.fn();
    gone.add(one);
    gone.add(other);

    gone.tell("dev");

    expect(one).toHaveBeenCalledExactlyOnceWith("dev");
    expect(other).toHaveBeenCalledExactlyOnceWith("dev");
  });

  test("stops telling a listener once it let go, and leaves the others", () => {
    const changed = listenerSet();
    const one = vi.fn();
    const other = vi.fn();
    const letGo = changed.add(one);
    changed.add(other);

    letGo();
    changed.tell();

    expect(one).not.toHaveBeenCalled();
    expect(other).toHaveBeenCalledTimes(1);
  });

  test("holds one listener once, however often it is added", () => {
    const changed = listenerSet();
    const listener = vi.fn();
    changed.add(listener);
    const letGo = changed.add(listener);

    changed.tell();
    expect(listener).toHaveBeenCalledTimes(1);

    letGo();
    changed.tell();
    expect(listener).toHaveBeenCalledTimes(1);
  });

  test("lets a listener let go while it is being told", () => {
    const changed = listenerSet();
    const later = vi.fn();
    const letGo = changed.add(() => letGo());
    changed.add(later);

    changed.tell();
    changed.tell();

    expect(later).toHaveBeenCalledTimes(2);
  });
});
