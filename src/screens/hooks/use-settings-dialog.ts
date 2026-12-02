import { useState } from "react";
import type { SettingsSection } from "@/lib/settings-search";

export interface SettingsDialogState {
  open: boolean;
  loaded: boolean;
  section: SettingsSection;
  show: (section?: SettingsSection) => void;
  hide: () => void;
  setSection: (section: SettingsSection) => void;
}

export function useSettingsDialog(): SettingsDialogState {
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [section, setSection] = useState<SettingsSection>("game");
  if (open && !loaded) setLoaded(true);

  return {
    open,
    loaded,
    section,
    show(wanted) {
      if (wanted) setSection(wanted);
      setOpen(true);
    },
    hide: () => setOpen(false),
    setSection,
  };
}
