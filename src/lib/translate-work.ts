import type { PickedFile, Work } from "@createrington/translate/window";
import { invoke } from "./invoke";
import type { Language } from "./language";

export type TranslationWork = Work;

export function getTranslationWork(
  language: Language,
): Promise<TranslationWork> {
  return invoke<TranslationWork>("translate_work", { language });
}

export function keepTranslationWork(
  language: Language,
  work: TranslationWork,
): Promise<void> {
  return invoke<void>("translate_work_keep", { language, work });
}

export function openTranslationFile(): Promise<PickedFile | null> {
  return invoke<PickedFile | null>("translate_file_open");
}

export function saveTranslationAs(
  language: Language,
  text: string,
): Promise<string | null> {
  return invoke<string | null>("translate_save", { language, text });
}

export function revealSavedTranslation(): Promise<void> {
  return invoke<void>("translate_saved_reveal");
}
