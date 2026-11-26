import { describe, expect, test } from "vitest";
import {
  counted,
  countedGrouped,
  dayInSentence,
  dayLabel,
  dayOf,
  plural,
  sizeLabel,
  textMatches,
  whenLabel,
} from "./format";

const NOW = new Date(2026, 9, 25, 14, 0);
const DAY: Intl.DateTimeFormatOptions = { day: "numeric", month: "short" };
const DAY_AND_YEAR: Intl.DateTimeFormatOptions = { ...DAY, year: "numeric" };
const TIME: Intl.DateTimeFormatOptions = { hour: "2-digit", minute: "2-digit" };

describe("sizeLabel", () => {
  test("reads like a file manager", () => {
    expect(sizeLabel(1_400_000_000)).toBe("1.4 GB");
    expect(sizeLabel(12_400_000_000)).toBe("12 GB");
    expect(sizeLabel(212_300_000)).toBe("212 MB");
    expect(sizeLabel(4_000)).toBe("4 KB");
  });

  test("keeps one decimal below ten of a unit and none from ten on", () => {
    expect(sizeLabel(2_440_000)).toBe("2.4 MB");
    expect(sizeLabel(1_000_000)).toBe("1.0 MB");
    expect(sizeLabel(9_940_000)).toBe("9.9 MB");
    expect(sizeLabel(9_960_000)).toBe("10 MB");
    expect(sizeLabel(12_300_000)).toBe("12 MB");
    expect(sizeLabel(9_960_000_000)).toBe("10 GB");
  });

  test("never shows a thousand of the smaller unit", () => {
    expect(sizeLabel(999_400)).toBe("999 KB");
    expect(sizeLabel(999_600)).toBe("1.0 MB");
    expect(sizeLabel(999_400_000)).toBe("999 MB");
    expect(sizeLabel(999_600_000)).toBe("1.0 GB");
  });

  test("never shows nothing for a file that is there", () => {
    expect(sizeLabel(0)).toBe("1 KB");
    expect(sizeLabel(300)).toBe("1 KB");
  });
});

describe("plural", () => {
  test("leaves the noun alone for one and adds an s for any other count", () => {
    expect(plural(1, "file")).toBe("file");
    expect(plural(0, "file")).toBe("files");
    expect(plural(2, "resource pack")).toBe("resource packs");
  });

  test("turns a y after a consonant into ies", () => {
    expect(plural(3, "entry")).toBe("entries");
    expect(plural(1, "entry")).toBe("entry");
    expect(plural(3, "day")).toBe("days");
  });
});

describe("counted", () => {
  test("puts the count before the noun it inflects", () => {
    expect(counted(1, "world")).toBe("1 world");
    expect(counted(0, "world")).toBe("0 worlds");
    expect(counted(219, "mod")).toBe("219 mods");
  });
});

describe("countedGrouped", () => {
  test("sets the thousands of a large count apart", () => {
    expect(countedGrouped(30559, "player")).toBe("30,559 players");
    expect(countedGrouped(1234567, "player")).toBe("1,234,567 players");
    expect(countedGrouped(1, "player")).toBe("1 player");
    expect(countedGrouped(999, "player")).toBe("999 players");
  });
});

describe("textMatches", () => {
  test("finds a part of any text in any case", () => {
    expect(textMatches("  test ", "Createrington Test")).toBe(true);
    expect(textMatches("CREATE", "createrington")).toBe(true);
    expect(textMatches("play.", "Main", "play.createrington.com")).toBe(true);
    expect(textMatches("mods", "Createrington", "Test")).toBe(false);
  });

  test("lets everything through while nothing is searched for", () => {
    expect(textMatches("", "Createrington")).toBe(true);
    expect(textMatches("   ", "Createrington")).toBe(true);
    expect(textMatches("")).toBe(true);
  });

  test("skips a text that is not there", () => {
    expect(textMatches("base", null, undefined, "Main base")).toBe(true);
    expect(textMatches("base", null, undefined)).toBe(false);
  });

  test("does not join two texts into a match", () => {
    expect(textMatches("ab", "a", "b")).toBe(false);
  });
});

describe("dayOf", () => {
  test("is the same for every moment of one day and differs for the next", () => {
    expect(dayOf(new Date(2026, 9, 25, 0, 0))).toBe(
      dayOf(new Date(2026, 9, 25, 23, 59)),
    );
    expect(dayOf(new Date(2026, 9, 26, 0, 0))).toBeGreaterThan(dayOf(NOW));
  });
});

describe("dayLabel", () => {
  test("names today and yesterday by the calendar day, not by hours", () => {
    expect(dayLabel(new Date(2026, 9, 25, 0, 5), NOW)).toBe("Today");
    expect(dayLabel(new Date(2026, 9, 25, 23, 59), NOW)).toBe("Today");
    expect(dayLabel(new Date(2026, 9, 24, 23, 59), NOW)).toBe("Yesterday");
    expect(dayLabel(new Date(2026, 9, 24, 0, 0), NOW)).toBe("Yesterday");
  });

  test("gives the date for anything older, with the year once it is another one", () => {
    const older = new Date(2026, 9, 3, 9);
    expect(dayLabel(older, NOW)).toBe(older.toLocaleDateString(undefined, DAY));
    const lastYear = new Date(2025, 8, 2);
    expect(dayLabel(lastYear, NOW)).toBe(
      lastYear.toLocaleDateString(undefined, DAY_AND_YEAR),
    );
  });

  test("gives the date for a day that is still to come", () => {
    const tomorrow = new Date(2026, 9, 26, 1);
    expect(dayLabel(tomorrow, NOW)).toBe(
      tomorrow.toLocaleDateString(undefined, DAY),
    );
  });

  test("names yesterday across the turn of a year", () => {
    const newYear = new Date(2027, 0, 1, 9);
    expect(dayLabel(new Date(2026, 11, 31, 22), newYear)).toBe("Yesterday");
  });
});

describe("dayInSentence", () => {
  test("writes the named days in lower case and leaves a date as it is", () => {
    expect(dayInSentence(new Date(2026, 9, 25, 0, 5), NOW)).toBe("today");
    expect(dayInSentence(new Date(2026, 9, 24, 23, 59), NOW)).toBe("yesterday");
    const older = new Date(2026, 9, 3, 9);
    expect(dayInSentence(older, NOW)).toBe(
      older.toLocaleDateString(undefined, DAY),
    );
  });
});

describe("whenLabel", () => {
  test("puts the time after today, yesterday and a date of this year", () => {
    const early = new Date(2026, 9, 25, 0, 5);
    expect(whenLabel(early, NOW)).toBe(
      `Today, ${early.toLocaleTimeString(undefined, TIME)}`,
    );
    const late = new Date(2026, 9, 24, 23, 55);
    expect(whenLabel(late, NOW)).toBe(
      `Yesterday, ${late.toLocaleTimeString(undefined, TIME)}`,
    );
    const older = new Date(2026, 9, 4, 18, 2);
    expect(whenLabel(older, NOW)).toBe(
      `${older.toLocaleDateString(undefined, DAY)}, ${older.toLocaleTimeString(undefined, TIME)}`,
    );
  });

  test("gives the date with its year, and no time, once the year is another one", () => {
    const then = new Date(2025, 11, 31, 12, 0);
    expect(whenLabel(then, NOW)).toBe(
      then.toLocaleDateString(undefined, DAY_AND_YEAR),
    );
  });

  test("keeps the time for yesterday across the turn of a year", () => {
    const newYear = new Date(2027, 0, 1, 9);
    const eve = new Date(2026, 11, 31, 22, 10);
    expect(whenLabel(eve, newYear)).toBe(
      `Yesterday, ${eve.toLocaleTimeString(undefined, TIME)}`,
    );
  });
});
