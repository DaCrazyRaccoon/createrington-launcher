import { useEffect } from "react";
import { chooseFrame } from "@/lib/frame";
import { chooseMotion } from "@/lib/motion";
import type { LauncherValues } from "@/lib/settings";
import { chooseTheme } from "@/lib/theme";

interface AppearanceInput {
  stored: LauncherValues | null;
}

export function useAppearance({ stored }: AppearanceInput) {
  const reduceMotion = stored?.reduceMotion;
  const theme = stored?.theme;
  const systemFrame = stored?.systemWindowFrame;

  useEffect(() => {
    if (reduceMotion) chooseMotion(reduceMotion);
  }, [reduceMotion]);

  useEffect(() => {
    if (theme) chooseTheme(theme);
  }, [theme]);

  useEffect(() => {
    if (systemFrame !== undefined) chooseFrame(systemFrame);
  }, [systemFrame]);
}
