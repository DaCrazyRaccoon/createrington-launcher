import { i18n } from "@lingui/core";
import { messages } from "@/locales/en.po";
import { pseudoOf } from "./pseudo";

const SOURCE_LANGUAGE = "en";

export function loadLanguage() {
  const pseudo = import.meta.env.DEV && import.meta.env.VITE_PSEUDO === "1";
  i18n.loadAndActivate({
    locale: SOURCE_LANGUAGE,
    messages: pseudo ? pseudoOf(messages) : messages,
  });
}
