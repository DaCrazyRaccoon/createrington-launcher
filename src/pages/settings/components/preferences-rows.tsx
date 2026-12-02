import {
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import type { LauncherUpdates, StartPage } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { Choices } from "@/pages/settings/components/choices";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { SettingsValues } from "@/lib/settings-form";
import { Select } from "@/components/ui/select";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type ShownField =
  "serversShown" | "savesShown" | "screenshotsShown" | "schematicsShown";

const ROWS = SETTINGS.preferences;

const START_PAGES: { value: StartPage; label: MessageDescriptor }[] = [
  {
    value: "lastOpened",
    label: msg({
      message: "Last opened",
      comment: "Start page: the page that was open when the launcher closed",
    }),
  },
  { value: "library", label: msg`Library` },
];

const LAUNCHER_UPDATES: { value: LauncherUpdates; label: MessageDescriptor }[] =
  [
    { value: "ask", label: msg`Ask first` },
    {
      value: "automatic",
      label: msg({
        message: "Automatic",
        context: "Launcher updates",
        comment: "Launcher updates install without asking",
      }),
    },
  ];

const HIDEABLE: {
  field: ShownField;
  setting: "servers" | "saves" | "screenshots" | "schematics";
}[] = [
  { field: "serversShown", setting: "servers" },
  { field: "savesShown", setting: "saves" },
  { field: "screenshotsShown", setting: "screenshots" },
  { field: "schematicsShown", setting: "schematics" },
];

export function PreferencesRows() {
  const { stored, draft } = useSettings().form;
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);

  return (
    <>
      <SettingsSection>
        <SettingRow setting={ROWS.startPage}>
          <Select
            value={values.startPage}
            onValueChange={(next) => change({ startPage: next })}
          >
            <SelectTrigger
              size="sm"
              aria-label={i18n._(ROWS.startPage.name)}
              className="w-40"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {START_PAGES.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {i18n._(label)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title={t`Updates`}>
        <SettingRow setting={ROWS.launcherUpdates}>
          <Choices
            name={i18n._(ROWS.launcherUpdates.name)}
            value={values.launcherUpdates}
            options={LAUNCHER_UPDATES.map(({ value, label }) => ({
              value,
              label: i18n._(label),
            }))}
            onChoose={(launcherUpdates) => change({ launcherUpdates })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.releaseNotes}>
          <Switch
            checked={values.releaseNotesShown}
            aria-label={i18n._(ROWS.releaseNotes.name)}
            onCheckedChange={(on) => change({ releaseNotesShown: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title={t`Sidebar`}>
        {HIDEABLE.map(({ field, setting }) => (
          <SettingRow key={field} setting={ROWS[setting]}>
            <Switch
              checked={values[field]}
              aria-label={i18n._(ROWS[setting].name)}
              onCheckedChange={(on) => change({ [field]: on })}
            />
          </SettingRow>
        ))}
      </SettingsSection>
    </>
  );
}
