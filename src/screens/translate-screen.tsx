import { useState } from "react";
import {
  keepLanguage,
  languageToTranslate,
  translatedLanguages,
} from "@createrington/translate/languages";
import {
  linkOfWindow,
  sourceOf,
  TranslateWindow,
  WINDOW_TITLE,
  type Files,
} from "@createrington/translate/window";
import { TitleBar } from "@/components/title-bar/title-bar";
import { useLoaded } from "@/hooks/use-loaded";
import { LANGUAGES, languageStored, SOURCE_LANGUAGE } from "@/lib/language";
import { TRANSLATING_GUIDE, TRANSLATIONS_FOLDER } from "@/lib/languages";
import { openLink } from "@/lib/links";
import {
  getTranslationWork,
  keepTranslationWork,
  openTranslationFile,
  revealSavedTranslation,
  saveTranslationAs,
} from "@/lib/translate-work";

const texts = import.meta.glob<string>("../locales/*.po", {
  query: "?raw",
  import: "default",
});
const link = linkOfWindow();
const offered = translatedLanguages(LANGUAGES);
const files: Files = {
  keep: keepTranslationWork,
  open: openTranslationFile,
  save: saveTranslationAs,
  showSaved: revealSavedTranslation,
  howToSend: () => openLink(TRANSLATING_GUIDE),
  folder: TRANSLATIONS_FOLDER,
};

function textOf(language: string): Promise<string> {
  const load = texts[`../locales/${language}.po`];
  return load ? load() : Promise.reject(new Error(`no ${language}.po`));
}

async function load(language: string) {
  const [english, translated, work] = await Promise.all([
    textOf(SOURCE_LANGUAGE),
    textOf(language),
    getTranslationWork(language),
  ]);
  return { source: await sourceOf(english, translated, language), work };
}

export function TranslateScreen() {
  const [language, setLanguage] = useState(
    () => languageToTranslate(LANGUAGES, languageStored()) ?? SOURCE_LANGUAGE,
  );
  const {
    value: loaded,
    failed,
    error,
    retry,
  } = useLoaded(() => load(language), { key: language });

  return (
    <div className="bg-background text-foreground flex h-full flex-col">
      <TitleBar title={WINDOW_TITLE} />
      <TranslateWindow
        link={link}
        languages={offered}
        language={language}
        loaded={loaded}
        unread={failed ? { error } : null}
        onRetry={retry}
        files={files}
        onLanguage={(code) => {
          keepLanguage(code);
          setLanguage(code);
        }}
      />
    </div>
  );
}
