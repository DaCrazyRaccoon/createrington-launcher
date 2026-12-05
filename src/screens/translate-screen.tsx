import { useState } from "react";
import {
  keepLanguage,
  languageToTranslate,
  translatedLanguages,
} from "@createrington/translate/languages";
import {
  catalogueOf,
  linkOfWindow,
  TranslateWindow,
  WINDOW_TITLE,
} from "@createrington/translate/window";
import { TitleBar } from "@/components/title-bar/title-bar";
import { useLoaded } from "@/hooks/use-loaded";
import { LANGUAGES, languageStored, SOURCE_LANGUAGE } from "@/lib/language";

const sources = import.meta.glob<string>("../locales/*.po", {
  query: "?raw",
  import: "default",
});
const link = linkOfWindow();
const offered = translatedLanguages(LANGUAGES);

function sourceOf(language: string): Promise<string> {
  const load = sources[`../locales/${language}.po`];
  return load ? load() : Promise.reject(new Error(`no ${language}.po`));
}

export function TranslateScreen() {
  const [language, setLanguage] = useState(
    () => languageToTranslate(LANGUAGES, languageStored()) ?? SOURCE_LANGUAGE,
  );
  const { value: catalogue } = useLoaded(
    () =>
      Promise.all([sourceOf(SOURCE_LANGUAGE), sourceOf(language)]).then(
        ([english, translated]) => catalogueOf(english, translated, language),
      ),
    { key: language },
  );

  return (
    <div className="bg-background text-foreground flex h-full flex-col">
      <TitleBar title={WINDOW_TITLE} />
      <TranslateWindow
        link={link}
        languages={offered}
        language={language}
        catalogue={catalogue}
        onLanguage={(code) => {
          keepLanguage(code);
          setLanguage(code);
        }}
      />
    </div>
  );
}
