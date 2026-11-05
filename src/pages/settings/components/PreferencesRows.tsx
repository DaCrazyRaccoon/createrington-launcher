import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import type { StartPage } from "@/lib/settings";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

type ShownField =
  "serversShown" | "savesShown" | "screenshotsShown" | "schematicsShown";

const START_PAGES: { value: StartPage; label: string }[] = [
  { value: "lastOpened", label: "Last opened" },
  { value: "library", label: "Library" },
];

const HIDEABLE: { field: ShownField; name: string; hint: string }[] = [
  {
    field: "serversShown",
    name: "Servers",
    hint: "Your servers and who is online",
  },
  {
    field: "savesShown",
    name: "Saves",
    hint: "Worlds and backups of the open modpack",
  },
  {
    field: "screenshotsShown",
    name: "Screenshots",
    hint: "Screenshots and videos of the open modpack",
  },
  {
    field: "schematicsShown",
    name: "Schematics",
    hint: "Shown only for modpacks that have schematics",
  },
];

const START_NAME = "Start page";
const PACKS_NAME = "Createrington packs";
const NOTES_NAME = "Release notes";
const INSTALLS_NAME = "Finished installs";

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
        <SettingRow
          name={START_NAME}
          hint="What the launcher shows when it opens"
        >
          <Select
            value={values.startPage}
            onValueChange={(next) => change({ startPage: next as StartPage })}
          >
            <SelectTrigger size="sm" aria-label={START_NAME} className="w-40">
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
        {HIDEABLE.map(({ field, name, hint }) => (
          <SettingRow key={field} name={name} hint={hint}>
            <Switch
              checked={values[field]}
              aria-label={name}
              onCheckedChange={(on) => change({ [field]: on })}
            />
          </SettingRow>
        ))}
      </SettingsSection>
      <SettingsSection title="Library">
        <SettingRow
          name={PACKS_NAME}
          hint="The Createrington tab when adding an instance"
        >
          <Switch
            checked={values.createringtonPacksShown}
            aria-label={PACKS_NAME}
            onCheckedChange={(on) => change({ createringtonPacksShown: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Updates">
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
        <SettingRow
          name={INSTALLS_NAME}
          hint="A desktop notification when an install finishes while the launcher is minimised"
        >
          <Switch
            checked={values.installNotifications}
            aria-label={INSTALLS_NAME}
            onCheckedChange={(on) => change({ installNotifications: on })}
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}
