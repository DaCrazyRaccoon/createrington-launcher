import { i18n } from "@lingui/core";
import { invoke } from "./invoke";
import {
  chooseLanguage,
  languageAsked,
  LANGUAGES,
  languageShown,
  languageStored,
} from "./language";
import { listenerSet } from "./listeners";
import { getLauncherSettings } from "./settings";
import { reloadWindow } from "./window";

const ASKED = "translate";
const AROUND_THE_PAGE = "[data-title-bar], aside";

let label: string | null = null;
const listeners = listenerSet();

export function onTranslatingChange(listener: () => void): () => void {
  return listeners.add(listener);
}

export function translatingLabelNow(): string | null {
  return label;
}

export function isTranslating(): boolean {
  return (
    __TRANSLATE__ && new URLSearchParams(window.location.search).has(ASKED)
  );
}

export function openTranslateWindow(): Promise<void> {
  return invoke<void>("translate_open");
}

function addressAsked(asked: boolean): URL {
  const address = new URL(window.location.href);
  if (asked) address.searchParams.set(ASKED, "1");
  else address.searchParams.delete(ASKED);
  return address;
}

export async function enterTranslateMode(): Promise<void> {
  await openTranslateWindow();
  if (label !== null) return;
  const { languageToTranslate } =
    await import("@createrington/translate/languages");
  const language = languageToTranslate(LANGUAGES, languageAsked());
  if (language === null) return;
  window.history.replaceState(null, "", addressAsked(true));
  if (language === languageAsked()) reloadWindow();
  else chooseLanguage(language);
}

function leave(stop: () => void) {
  stop();
  label = null;
  listeners.tell();
  window.history.replaceState(null, "", addressAsked(false));
  void getLauncherSettings()
    .then(
      ({ language }) => languageShown(language),
      () => languageStored(),
    )
    .then(chooseLanguage);
}

export function startTranslateMode(redraw: () => void): Promise<void> | null {
  if (__TRANSLATE__ && isTranslating()) {
    return Promise.all([
      import("@createrington/translate/probe"),
      import("@createrington/translate/languages"),
    ])
      .then(([probe, { translatingLabel }]) => {
        const language = languageAsked();
        const stop = probe.startProbe({
          i18n,
          link: probe.linkOfProbe(),
          language,
          regions: [
            { selector: AROUND_THE_PAGE, label: probe.AROUND_THE_PAGE },
          ],
          redraw,
          onLanguage: chooseLanguage,
          onLeave: () => leave(stop),
        });
        label = translatingLabel(language);
        listeners.tell();
      })
      .catch(() => undefined);
  }
  return null;
}
