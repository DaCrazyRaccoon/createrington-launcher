import { i18n } from "@lingui/core";
import { afterEach, describe, expect, test, vi } from "vitest";
import {
  chooseLanguage,
  languageAsked,
  LANGUAGES,
  languageShown,
  loadLanguage,
} from "./language";
import { reloadWindowWith } from "./window";

vi.mock("./window", () => ({
  reloadWindowWith: vi.fn((name: string, value: string) =>
    window.history.replaceState(null, "", `?${name}=${value}`),
  ),
}));
vi.mock("@/locales/en.po", () => ({
  messages: { close: "Close", open: "Open" },
}));
vi.mock("@/locales/sk.po", () => ({ messages: { close: "Zavrieť" } }));

function startedIn(language: string) {
  document.documentElement.dataset.language = language;
}

afterEach(() => {
  window.history.replaceState(null, "", window.location.pathname);
  delete document.documentElement.dataset.language;
  i18n.loadAndActivate({ locale: "en", messages: {} });
  vi.mocked(reloadWindowWith).mockClear();
});

describe("LANGUAGES", () => {
  test("lists English first and every language that has a file", () => {
    expect(LANGUAGES[0]).toBe("en");
    expect([...LANGUAGES].sort()).toEqual(["cs", "de", "en", "fr", "sk"]);
  });
});

describe("languageShown", () => {
  test("is English for a language this launcher has no texts for", () => {
    expect(languageShown("sk")).toBe("sk");
    expect(languageShown("en")).toBe("en");
    expect(languageShown("pt-BR")).toBe("en");
  });
});

describe("languageAsked", () => {
  test("is English until the launcher says otherwise", () => {
    expect(languageAsked()).toBe("en");
  });

  test("is the language the launcher started with, and the picked one over it", () => {
    startedIn("cs");
    expect(languageAsked()).toBe("cs");

    window.history.replaceState(null, "", "?language=sk");
    expect(languageAsked()).toBe("sk");
  });
});

describe("loadLanguage", () => {
  test("shows English at once, with nothing to wait for", () => {
    expect(loadLanguage()).toBeNull();

    expect(i18n.locale).toBe("en");
    expect(i18n._("close")).toBe("Close");
    expect(document.documentElement.lang).toBe("en");
  });

  test("lays a language over the English, so what it lacks stays English", async () => {
    startedIn("sk");

    await loadLanguage();

    expect(i18n.locale).toBe("sk");
    expect(i18n._("close")).toBe("Zavrieť");
    expect(i18n._("open")).toBe("Open");
    expect(document.documentElement.lang).toBe("sk");
  });

  test("stays English for a language it has no texts for", () => {
    startedIn("xx");

    expect(loadLanguage()).toBeNull();
    expect(i18n.locale).toBe("en");
  });
});

describe("chooseLanguage", () => {
  test("leaves the window alone when the language is the one it shows", () => {
    startedIn("sk");

    chooseLanguage("sk");

    expect(reloadWindowWith).not.toHaveBeenCalled();
  });

  test("reloads the window once for a newly picked language", () => {
    chooseLanguage("sk");
    chooseLanguage("sk");

    expect(languageAsked()).toBe("sk");
    expect(reloadWindowWith).toHaveBeenCalledTimes(1);
    expect(reloadWindowWith).toHaveBeenCalledWith("language", "sk");
  });

  test("goes back to English from a language the launcher started with", () => {
    startedIn("sk");

    chooseLanguage("en");

    expect(languageAsked()).toBe("en");
    expect(reloadWindowWith).toHaveBeenCalledTimes(1);
  });
});
