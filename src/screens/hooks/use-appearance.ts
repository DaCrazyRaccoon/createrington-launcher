import { useEffect } from "react";
import { chooseFrame } from "@/lib/frame";
import { chooseLanguage } from "@/lib/language";
import { chooseMotion } from "@/lib/motion";
import type { LauncherValues } from "@/lib/settings";
import { chooseTheme } from "@/lib/theme";
import { isTranslating } from "@/lib/translate-mode";

interface AppearanceInput {
  stored: LauncherValues | null;
}

export function useAppearance({ stored }: AppearanceInput) {
  const reduceMotion = stored?.reduceMotion;
  const theme = stored?.theme;
  const systemFrame = stored?.systemWindowFrame;
  const language = stored?.language;

  useEffect(() => {
    if (reduceMotion) chooseMotion(reduceMotion);
  }, [reduceMotion]);

  useEffect(() => {
    if (theme) chooseTheme(theme);
  }, [theme]);

  useEffect(() => {
    if (systemFrame !== undefined) chooseFrame(systemFrame);
  }, [systemFrame]);

  useEffect(() => {
    if (language && !isTranslating()) chooseLanguage(language);
  }, [language]);
}
