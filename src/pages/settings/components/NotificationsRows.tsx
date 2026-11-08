import { Switch } from "@createrington/ui";
import { SETTINGS } from "@/lib/settingsSearch";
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

const ROWS = SETTINGS.notifications;

const NOTICES: {
  field: NoticeField;
  setting: "finished" | "failures" | "updates" | "crashes";
  desktopOnly: boolean;
}[] = [
  { field: "finishedNotifications", setting: "finished", desktopOnly: false },
  { field: "failureNotifications", setting: "failures", desktopOnly: true },
  { field: "updateNotifications", setting: "updates", desktopOnly: false },
  { field: "crashNotifications", setting: "crashes", desktopOnly: true },
];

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
      <SettingsSection>
        <SettingRow setting={ROWS.desktop}>
          <Switch
            checked={values.desktopNotifications}
            aria-label={ROWS.desktop.name}
            onCheckedChange={(on) => change({ desktopNotifications: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection>
        {NOTICES.map(({ field, setting, desktopOnly }) => {
          const unseen = desktopOnly && !values.desktopNotifications;
          return (
            <SettingRow key={field} setting={ROWS[setting]}>
              <Hint text={DESKTOP_ONLY_HINT} side="top" when={() => unseen}>
                <span className="inline-flex">
                  <Switch
                    checked={values[field]}
                    aria-label={ROWS[setting].name}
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
    </>
  );
}
