import { Switch } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { SETTINGS } from "@/lib/settings-search";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { SettingsValues } from "@/lib/settings-form";
import { Blocked } from "@/components/ui/blocked";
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

export function NotificationsRows() {
  const { stored, draft } = useSettings().form;
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);

  return (
    <>
      <SettingsSection>
        <SettingRow setting={ROWS.desktop}>
          <Switch
            checked={values.desktopNotifications}
            aria-label={i18n._(ROWS.desktop.name)}
            onCheckedChange={(on) => change({ desktopNotifications: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection>
        {NOTICES.map(({ field, setting, desktopOnly }) => {
          const unseen = desktopOnly && !values.desktopNotifications;
          return (
            <SettingRow key={field} setting={ROWS[setting]}>
              <Blocked
                reason={unseen ? t`Shown only as a desktop notification` : null}
                wrapped
              >
                <Switch
                  checked={values[field]}
                  aria-label={i18n._(ROWS[setting].name)}
                  onCheckedChange={(on) => change({ [field]: on })}
                />
              </Blocked>
            </SettingRow>
          );
        })}
      </SettingsSection>
    </>
  );
}
