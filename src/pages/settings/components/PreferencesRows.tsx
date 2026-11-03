import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
  Tabs,
  TabsList,
} from "@createrington/ui";
import type { ReduceMotion, StartPage } from "@/lib/settings";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";
import { SegmentTab } from "@/components/ui/tabs";
import { ValueSlider } from "@/components/ui/value-slider";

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

const MOTION: { value: ReduceMotion; label: string }[] = [
  { value: "system", label: "System" },
  { value: "on", label: "On" },
  { value: "off", label: "Off" },
];

const START_NAME = "Start page";
const SCALE_NAME = "Interface scale";
const MOTION_NAME = "Reduce motion";

interface PreferencesRowsProps {
  form: SettingsForm;
}

export function PreferencesRows({
  form: { stored, draft },
}: PreferencesRowsProps) {
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const scale = stored.interfaceScale;
  const chooseScale = (interfaceScale: number) => change({ interfaceScale });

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
      <SettingsSection title="Display">
        <SettingRow
          name={SCALE_NAME}
          hint="Size of text and controls in the launcher"
        >
          <ValueSlider
            label={SCALE_NAME}
            value={values.interfaceScale}
            min={scale.min}
            max={scale.max}
            step={scale.step}
            show={(percent) => `${percent}%`}
            onMove={chooseScale}
            onChoose={chooseScale}
          />
        </SettingRow>
        <SettingRow
          name={MOTION_NAME}
          hint="Fades and slides of pages, dialogs and the save bar"
        >
          <Tabs
            value={values.reduceMotion}
            className="contents"
            onValueChange={(next) =>
              change({ reduceMotion: next as ReduceMotion })
            }
          >
            <TabsList aria-label={MOTION_NAME} className="h-8 shrink-0 p-0.5">
              {MOTION.map(({ value, label }) => (
                <SegmentTab key={value} value={value}>
                  {label}
                </SegmentTab>
              ))}
            </TabsList>
          </Tabs>
        </SettingRow>
      </SettingsSection>
    </>
  );
}
