import {
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import type { LauncherUpdates, StartPage } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { Choices } from "@/pages/settings/components/Choices";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import type { SettingsValues } from "@/lib/settingsForm";
import { Select } from "@/components/ui/select";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type ShownField =
  "serversShown" | "savesShown" | "screenshotsShown" | "schematicsShown";

const ROWS = SETTINGS.preferences;

const START_PAGES: { value: StartPage; label: string }[] = [
  { value: "lastOpened", label: "Last opened" },
  { value: "library", label: "Library" },
];

const LAUNCHER_UPDATES: { value: LauncherUpdates; label: string }[] = [
  { value: "ask", label: "Ask first" },
  { value: "automatic", label: "Automatic" },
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

interface PreferencesRowsProps {
  form: SettingsForm;
}

export function PreferencesRows({
  form: { stored, draft },
}: PreferencesRowsProps) {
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
              aria-label={ROWS.startPage.name}
              className="w-40"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {START_PAGES.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Updates">
        <SettingRow setting={ROWS.launcherUpdates}>
          <Choices
            name={ROWS.launcherUpdates.name}
            value={values.launcherUpdates}
            options={LAUNCHER_UPDATES}
            onChoose={(launcherUpdates) => change({ launcherUpdates })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.releaseNotes}>
          <Switch
            checked={values.releaseNotesShown}
            aria-label={ROWS.releaseNotes.name}
            onCheckedChange={(on) => change({ releaseNotesShown: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Sidebar">
        {HIDEABLE.map(({ field, setting }) => (
          <SettingRow key={field} setting={ROWS[setting]}>
            <Switch
              checked={values[field]}
              aria-label={ROWS[setting].name}
              onCheckedChange={(on) => change({ [field]: on })}
            />
          </SettingRow>
        ))}
      </SettingsSection>
    </>
  );
}
