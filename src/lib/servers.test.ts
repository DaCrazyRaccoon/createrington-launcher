import { describe, expect, test } from "vitest";
import {
  iconOf,
  isInFilter,
  motdLines,
  playersLine,
  serverMatches,
  starredFirst,
  type ServerRow,
  type ServerStatus,
} from "./servers";

function status(overrides: Partial<ServerStatus> = {}): ServerStatus {
  return {
    state: "online",
    online: 7,
    max: 40,
    players: [],
    favicon: null,
    motd: [],
    checkedAt: 1_790_000_000,
    ...overrides,
  };
}

function row(overrides: Partial<ServerRow> = {}): ServerRow {
  return {
    key: "mc.createrington.com",
    name: "Rails 'n Sails",
    address: "mc.createrington.com",
    icon: "data:image/png;base64,aWNvbg==",
    instances: ["a"],
    starred: false,
    status: status(),
    ...overrides,
  };
}

describe("serverMatches", () => {
  test("matches the name or the address, ignoring case and spaces around", () => {
    expect(serverMatches(row(), "")).toBe(true);
    expect(serverMatches(row(), "  rails ")).toBe(true);
    expect(serverMatches(row(), "CREATERINGTON")).toBe(true);
    expect(serverMatches(row(), "test")).toBe(false);
  });
});

describe("isInFilter", () => {
  test("keeps every server for all and only the state asked for otherwise", () => {
    const offline = row({ status: status({ state: "offline" }) });
    const unknown = row({ status: status({ state: "unknown" }) });
    expect([row(), offline, unknown].every((r) => isInFilter(r, "all"))).toBe(
      true,
    );
    expect(isInFilter(row(), "online")).toBe(true);
    expect(isInFilter(offline, "online")).toBe(false);
    expect(isInFilter(offline, "offline")).toBe(true);
    expect(isInFilter(unknown, "offline")).toBe(false);
    expect(isInFilter(row({ starred: true }), "starred")).toBe(true);
    expect(isInFilter(offline, "starred")).toBe(false);
  });
});

describe("starredFirst", () => {
  test("moves starred servers up and keeps the order otherwise", () => {
    const rows = [
      row({ key: "a" }),
      row({ key: "b", starred: true }),
      row({ key: "c" }),
      row({ key: "d", starred: true }),
    ];
    expect(starredFirst(rows).map((r) => r.key)).toEqual(["b", "d", "a", "c"]);
    expect(rows.map((r) => r.key)).toEqual(["a", "b", "c", "d"]);
  });
});

describe("playersLine", () => {
  test("counts the players of an online server and says nothing otherwise", () => {
    expect(playersLine(status())).toBe("7/40");
    expect(playersLine(status({ online: 0 }))).toBe("Nobody is playing");
    expect(playersLine(status({ state: "offline" }))).toBe("");
    expect(playersLine(status({ state: "unknown" }))).toBe("");
  });
});

describe("iconOf", () => {
  test("prefers the icon the server sent over the one in the game's list", () => {
    expect(iconOf(row())).toBe("data:image/png;base64,aWNvbg==");
    expect(
      iconOf(
        row({ status: status({ favicon: "data:image/png;base64,bmV3" }) }),
      ),
    ).toBe("data:image/png;base64,bmV3");
    expect(iconOf(row({ icon: null }))).toBeNull();
  });
});

describe("motdLines", () => {
  test("shows at most the two lines the game shows", () => {
    const three = status({
      motd: [[{ text: "a" }], [{ text: "b" }], [{ text: "c" }]],
    });
    expect(motdLines(three).map((line) => line[0].text)).toEqual(["a", "b"]);
    expect(motdLines(status())).toEqual([]);
  });
});
