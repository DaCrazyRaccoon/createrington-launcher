import { i18n, type Messages } from "@lingui/core";
import { messages as english } from "@/locales/en.po";
import type { Language } from "./generated/Language";
import { pseudoOf } from "./pseudo";
import { reloadWindowWith } from "./window";

export type { Language };

export const SOURCE_LANGUAGE: Language = "en";
const PICKED = "language";
const CATALOGUE = /([^/]+)[.]po$/;

const catalogues = import.meta.glob<{ messages: Messages }>([
  "@/locales/*.po",
  "!@/locales/en.po",
]);

const loaders = new Map(
  Object.entries(catalogues).flatMap(([path, load]) => {
    const code = CATALOGUE.exec(path)?.[1];
    return code ? [[code, load] as const] : [];
  }),
);

export const LANGUAGES: Language[] = [SOURCE_LANGUAGE, ...loaders.keys()];

export function languageShown(language: Language): Language {
  return LANGUAGES.includes(language) ? language : SOURCE_LANGUAGE;
}

export function languageStored(): Language {
  return document.documentElement.dataset.language ?? SOURCE_LANGUAGE;
}

export function languageAsked(): Language {
  return (
    new URLSearchParams(window.location.search).get(PICKED) ?? languageStored()
  );
}

function activate(language: Language, messages: Messages) {
  const pseudo = import.meta.env.DEV && import.meta.env.VITE_PSEUDO === "1";
  i18n.loadAndActivate({
    locale: language,
    messages: pseudo ? pseudoOf(messages) : messages,
  });
  document.documentElement.lang = language;
}

export function loadLanguage(): Promise<void> | null {
  const asked = languageAsked();
  const load = loaders.get(asked);
  activate(SOURCE_LANGUAGE, english);
  if (!load) return null;
  return load().then(
    ({ messages }) => activate(asked, { ...english, ...messages }),
    () => undefined,
  );
}

export function chooseLanguage(language: Language) {
  if (language === languageAsked()) return;
  reloadWindowWith(PICKED, language);
}
