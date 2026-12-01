import { describe, expect, test, vi } from "vitest";
import { languageLabel, languageName, translatedShare } from "./languages";

vi.mock("../locales/progress.json", () => ({
  default: { sk: 42, cs: 100, de: 0 },
}));

describe("languageName", () => {
  test("names a language in the language itself, with a capital", () => {
    expect(languageName("en")).toBe("English");
    expect(languageName("sk")).toBe("Slovenčina");
    expect(languageName("cs")).toBe("Čeština");
    expect(languageName("de")).toBe("Deutsch");
    expect(languageName("fr")).toBe("Français");
  });
});

describe("translatedShare", () => {
  test("is whole for English and nothing for a language without a count", () => {
    expect(translatedShare("en")).toBe(100);
    expect(translatedShare("sk")).toBe(42);
    expect(translatedShare("fr")).toBe(0);
  });
});

describe("languageLabel", () => {
  test("says how far a language is until it is whole", () => {
    expect(languageLabel("en")).toBe("English");
    expect(languageLabel("cs")).toBe("Čeština");
    expect(languageLabel("sk")).toBe("Slovenčina (42%)");
    expect(languageLabel("de")).toBe("Deutsch (0%)");
  });
});
