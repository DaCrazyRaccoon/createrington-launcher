import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import type { StartPage } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type ShownField =
  "serversShown" | "savesShown" | "screenshotsShown" | "schematicsShown";

const ROWS = SETTINGS.preferences;

const START_PAGES: { value: StartPage; label: string }[] = [
  { value: "lastOpened", label: "Last opened" },
  { value: "library", label: "Library" },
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
      <SettingsSection title="Start">
        <SettingRow setting={ROWS.startPage}>
          <Select
            value={values.startPage}
            onValueChange={(next) => change({ startPage: next as StartPage })}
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
