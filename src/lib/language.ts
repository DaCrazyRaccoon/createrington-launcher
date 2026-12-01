import { i18n } from "@lingui/core";

const SOURCE_LANGUAGE = "en";

export async function loadLanguage(): Promise<void> {
  const { messages } = await import("@/locales/en.po");
  if (import.meta.env.DEV && import.meta.env.VITE_PSEUDO === "1") {
    const { pseudoOf } = await import("./pseudo");
    i18n.loadAndActivate({
      locale: SOURCE_LANGUAGE,
      messages: pseudoOf(messages),
    });
    return;
  }
  i18n.loadAndActivate({ locale: SOURCE_LANGUAGE, messages });
}
