import { useLoaded } from "@/hooks/use-loaded";
import {
  clearCurseforgeKey,
  getCurseforgeKeyStatus,
  setCurseforgeKey,
  type KeyStatus,
} from "@/lib/curseforge";
import { refusal } from "@/lib/draft";
import {
  getLauncherSettings,
  resetLauncherSettings,
  saveLauncherSettings,
  type LauncherValues,
} from "@/lib/settings";
import {
  launcherChangeOf,
  settingsFieldOf,
  settingsValuesOf,
  type SettingsValues,
} from "@/lib/settings-form";
import { useDraft, type Draft, type Store } from "@/hooks/use-draft";

export interface SettingsForm {
  stored: LauncherValues | null;
  keyStatus: KeyStatus | null;
  failed: boolean;
  error: unknown;
  draft: Draft<SettingsValues>;
  retry: () => void;
  reset: () => Promise<void>;
}

const SCOPE = "launcher";

function getKeyStatus(): Promise<KeyStatus> {
  return getCurseforgeKeyStatus().catch((): KeyStatus => "none");
}

function storeKey(key: string): Promise<KeyStatus> {
  const typed = key.trim();
  return typed ? setCurseforgeKey(typed) : clearCurseforgeKey();
}

export function useSettingsForm(): SettingsForm {
  const settings = useLoaded(getLauncherSettings);
  const key = useLoaded(getKeyStatus);
  const stored = settings.value;
  const keyStatus = key.value;

  const values =
    stored && keyStatus ? settingsValuesOf(stored, keyStatus) : null;

  const store: Store<SettingsValues> = async (changes, settled) => {
    if (!values) return;
    const { curseforgeKey, ...launcher } = changes;
    const change =
      Object.keys(launcher).length > 0 && launcherChangeOf(launcher, values);
    if (typeof curseforgeKey === "string") {
      const status = await storeKey(curseforgeKey).catch((error: unknown) => {
        throw refusal<SettingsValues>("curseforgeKey", error);
      });
      key.change(() => status);
      settled(["curseforgeKey"]);
    }
    if (change) {
      const saved = await saveLauncherSettings(change).catch(
        (error: unknown) => {
          throw refusal<SettingsValues>(settingsFieldOf(error), error);
        },
      );
      settings.change(() => saved);
    }
  };

  const draft = useDraft(values, SCOPE, store);

  return {
    stored,
    keyStatus,
    failed: settings.failed && stored === null,
    error: settings.error,
    draft,
    retry: settings.retry,
    reset: async () => {
      const values = await resetLauncherSettings();
      draft.revert();
      settings.change(() => values);
    },
  };
}
