import { createContext, useContext } from "react";
import type { Overrides } from "@/lib/settings";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";

export interface SettingsState {
  form: SettingsForm;
  overrides: Overrides | null;
  playing: boolean;
  onOpenOptions: (instance: string) => void;
}

export const SettingsContext = createContext<SettingsState | null>(null);

export function useSettings(): SettingsState {
  const state = useContext(SettingsContext);
  if (!state) throw new Error("useSettings is called outside Settings");
  return state;
}
