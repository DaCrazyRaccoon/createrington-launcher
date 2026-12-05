import { describe, expect, test } from "vitest";
import { problemsOf } from "./locale-problems.mjs";

describe("problemsOf", () => {
  test("takes a translation that rewords and reorders", () => {
    expect(
      problemsOf(
        "Move it to the {folder} folder",
        "Presuňte ho do priečinka {folder}",
      ),
    ).toEqual([]);
    expect(
      problemsOf(
        "<0>{first} and {second}</0> require it.",
        "Vyžadujú ho <0>{second} a {first}</0>.",
      ),
    ).toEqual([]);
  });

  test("takes the words of a plural form for words, not for values", () => {
    expect(
      problemsOf(
        "{0, plural, one {Copy # part} other {Copy # parts}}",
        "{0, plural, one {Kopírovať # časť} few {Kopírovať # časti} other {Kopírovať # častí}}",
      ),
    ).toEqual([]);
    expect(
      problemsOf(
        "{count, plural, one {Open} other {Open all}}",
        "{count, plural, one {Otvoriť} few {Otvoriť všetky} other {Otvoriť všetky}}",
      ),
    ).toEqual([]);
  });

  test("finds the values inside the forms of a plural", () => {
    expect(
      problemsOf(
        "{worlds, plural, one {# world of {modpack}} other {# worlds of {modpack}}}",
        "{worlds, plural, one {# svet z {modpack}} few {# svety z {modpack}} other {# svetov z {modpack}}}",
      ),
    ).toEqual([]);
    expect(
      problemsOf(
        "{worlds, plural, one {# world of {modpack}} other {# worlds of {modpack}}}",
        "{worlds, plural, one {# svet} few {# svety} other {# svetov}}",
      ),
    ).toEqual(["the values differ: worlds for modpack, worlds"]);
  });

  test("refuses a value under another name and one that is left out", () => {
    expect(
      problemsOf("Install from {twinSite}", "Nainštalovať z {stranka}"),
    ).toEqual(["the values differ: stranka for twinSite"]);
    expect(problemsOf("Delete {name}?", "Odstrániť?")).toEqual([
      "the values differ: none for name",
    ]);
  });

  test("takes a mark that every form of a plural carries", () => {
    const english =
      "<0>{more, plural, one {{first} and # more} other {{first} and # more}}</0> require it.";

    expect(
      problemsOf(
        english,
        "{more, plural, one {<0>{first} + #</0> a.} few {<0>{first} + #</0> b.} other {<0>{first} + #</0> c.}}",
      ),
    ).toEqual([]);
    expect(
      problemsOf(
        english,
        "{more, plural, one {<0>{first} + #</0> a.} other {{first} + # c.}}",
      ),
    ).toEqual(["the elements (<0>, </0>) differ from the English"]);
  });

  test("refuses braces that do not close", () => {
    const [problem] = problemsOf(
      "{count, plural, one {# world} other {# worlds}}",
      "{count, plural, one {# svet} other {# svetov}",
    );
    expect(problem).toMatch(/^the braces do not form a message: /);
  });

  test("refuses an element that is missing or added", () => {
    expect(
      problemsOf(
        "Delete the old file, <0>{replaced}</0>",
        "Odstráňte starý súbor, {replaced}",
      ),
    ).toEqual(["the elements (<0>, </0>) differ from the English"]);
  });

  test("refuses an address the English does not have and keeps one it has", () => {
    expect(
      problemsOf(
        "Get a key at https://example.org/keys",
        "Kľúč: https://example.org/keys",
      ),
    ).toEqual([]);
    expect(
      problemsOf("Open the page", "Otvorte https://other.example"),
    ).toEqual(["an address the English does not have: https://other.example"]);
  });
});
