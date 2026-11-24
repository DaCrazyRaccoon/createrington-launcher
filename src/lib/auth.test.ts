import { describe, expect, test, vi } from "vitest";
import { isMember, isSamePlayer, isTurnedAway, type Membership } from "./auth";

vi.mock("./invoke", () => ({ invoke: vi.fn() }));

const MEMBERSHIPS: [Membership, boolean, boolean][] = [
  ["member", true, false],
  ["not-a-member", false, true],
  ["banned", false, true],
  ["unknown", false, false],
];

describe("a membership", () => {
  test.each(MEMBERSHIPS)(
    "%s: a member %s, turned away %s",
    (membership, member, turnedAway) => {
      expect(isMember(membership)).toBe(member);
      expect(isTurnedAway(membership)).toBe(turnedAway);
    },
  );
});

describe("isSamePlayer", () => {
  test("reads a UUID the same with and without dashes, in either case", () => {
    expect(
      isSamePlayer(
        "069A79F4-44E9-4726-A5BE-FCA90E38AAF5",
        "069a79f444e94726a5befca90e38aaf5",
      ),
    ).toBe(true);
    expect(isSamePlayer("abc", "abc")).toBe(true);
  });

  test("tells two players apart", () => {
    expect(
      isSamePlayer(
        "069a79f4-44e9-4726-a5be-fca90e38aaf5",
        "069a79f4-44e9-4726-a5be-fca90e38aaf6",
      ),
    ).toBe(false);
  });
});
