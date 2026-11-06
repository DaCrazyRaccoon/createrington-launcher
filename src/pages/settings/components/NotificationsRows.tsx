import { Switch } from "@createrington/ui";
import type { LauncherUpdates } from "@/lib/settings";
import { Choices } from "@/pages/settings/components/Choices";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { Hint } from "@/components/ui/hint";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type NoticeField =
  | "finishedNotifications"
  | "updateNotifications"
  | "crashNotifications"
  | "failureNotifications";

const LAUNCHER_UPDATES: { value: LauncherUpdates; label: string }[] = [
  { value: "ask", label: "Ask first" },
  { value: "automatic", label: "Automatic" },
];

const NOTICES: {
  field: NoticeField;
  name: string;
  hint: string;
  desktopOnly: boolean;
}[] = [
  {
    field: "finishedNotifications",
    name: "Finished installs",
    hint: "When an install, update or repair finishes",
    desktopOnly: false,
  },
  {
    field: "updateNotifications",
    name: "Updates available",
    hint: "When the launcher, a modpack or its content has a newer version",
    desktopOnly: false,
  },
  {
    field: "crashNotifications",
    name: "Game crashes",
    hint: "When the game crashes while the launcher is in the background",
    desktopOnly: true,
  },
  {
    field: "failureNotifications",
    name: "Failed installs",
    hint: "When an install, update or repair fails while the launcher is in the background",
    desktopOnly: true,
  },
];

const UPDATES_NAME = "Launcher updates";
const NOTES_NAME = "Release notes";
const DESKTOP_NAME = "Desktop notifications";
const DESKTOP_ONLY_HINT = "Shown only as a desktop notification";

interface NotificationsRowsProps {
  form: SettingsForm;
}

export function NotificationsRows({
  form: { stored, draft },
}: NotificationsRowsProps) {
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);

  return (
    <>
      <SettingsSection title="Updates">
        <SettingRow
          name={UPDATES_NAME}
          hint="Install a new version when the launcher starts, or offer it in the sidebar"
        >
          <Choices
            name={UPDATES_NAME}
            value={values.launcherUpdates}
            options={LAUNCHER_UPDATES}
            onChoose={(launcherUpdates) => change({ launcherUpdates })}
          />
        </SettingRow>
        <SettingRow
          name={NOTES_NAME}
          hint="Open what changed after the launcher updates"
        >
          <Switch
            checked={values.releaseNotesShown}
            aria-label={NOTES_NAME}
            onCheckedChange={(on) => change({ releaseNotesShown: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Notifications">
        {NOTICES.map(({ field, name, hint, desktopOnly }) => {
          const unseen = desktopOnly && !values.desktopNotifications;
          return (
            <SettingRow key={field} name={name} hint={hint}>
              <Hint text={DESKTOP_ONLY_HINT} side="top" when={() => unseen}>
                <span className="inline-flex">
                  <Switch
                    checked={values[field]}
                    aria-label={name}
                    aria-disabled={unseen || undefined}
                    className="aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
                    onCheckedChange={(on) => {
                      if (!unseen) change({ [field]: on });
                    }}
                  />
                </span>
              </Hint>
            </SettingRow>
          );
        })}
      </SettingsSection>
      <SettingsSection title="Desktop">
        <SettingRow
          name={DESKTOP_NAME}
          hint="Show them outside the launcher while it is minimised or in the background"
        >
          <Switch
            checked={values.desktopNotifications}
            aria-label={DESKTOP_NAME}
            onCheckedChange={(on) => change({ desktopNotifications: on })}
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}
