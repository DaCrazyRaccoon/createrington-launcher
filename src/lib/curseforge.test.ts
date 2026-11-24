import { beforeEach, describe, expect, test, vi } from "vitest";
import {
  clearCurseforgeKey,
  onCurseforgeKeyChange,
  setCurseforgeKey,
} from "./curseforge";
import { invoke } from "./invoke";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const invoked = vi.mocked(invoke);
const REFUSED = { kind: "keyring", message: "The key could not be stored." };

beforeEach(() => {
  invoked.mockReset();
});

describe("the player's CurseForge key", () => {
  test("a stored key is handed to the launcher and its listeners are told", async () => {
    invoked.mockResolvedValue("set");
    const told = vi.fn();
    const stop = onCurseforgeKeyChange(told);

    await expect(setCurseforgeKey("$2a$10$abc")).resolves.toBe("set");

    expect(invoked).toHaveBeenCalledWith("curseforge_key_set", {
      key: "$2a$10$abc",
    });
    expect(told).toHaveBeenCalledTimes(1);
    stop();
  });

  test("a key CurseForge refuses is still a change the listeners hear", async () => {
    invoked.mockResolvedValue("refused");
    const told = vi.fn();
    const stop = onCurseforgeKeyChange(told);

    await expect(setCurseforgeKey("wrong")).resolves.toBe("refused");

    expect(told).toHaveBeenCalledTimes(1);
    stop();
  });

  test("a cleared key tells the listeners", async () => {
    invoked.mockResolvedValue("none");
    const told = vi.fn();
    const stop = onCurseforgeKeyChange(told);

    await expect(clearCurseforgeKey()).resolves.toBe("none");

    expect(invoked).toHaveBeenCalledWith("curseforge_key_clear");
    expect(told).toHaveBeenCalledTimes(1);
    stop();
  });

  test("a key that could not be stored or cleared tells nobody", async () => {
    invoked.mockRejectedValue(REFUSED);
    const told = vi.fn();
    const stop = onCurseforgeKeyChange(told);

    await expect(setCurseforgeKey("$2a$10$abc")).rejects.toBe(REFUSED);
    await expect(clearCurseforgeKey()).rejects.toBe(REFUSED);

    expect(told).not.toHaveBeenCalled();
    stop();
  });

  test("a listener that let go hears nothing more", async () => {
    invoked.mockResolvedValue("set");
    const told = vi.fn();
    onCurseforgeKeyChange(told)();

    await setCurseforgeKey("$2a$10$abc");

    expect(told).not.toHaveBeenCalled();
  });
});
