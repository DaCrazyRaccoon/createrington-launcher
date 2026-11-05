import { Switch } from "@createrington/ui";
import type { ReduceMotion } from "@/lib/settings";
import type { Theme } from "@/lib/theme";
import { Choices } from "@/pages/settings/components/Choices";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const THEMES: { value: Theme; label: string }[] = [
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
  { value: "system", label: "System" },
];

const MOTION: { value: ReduceMotion; label: string }[] = [
  { value: "system", label: "System" },
  { value: "on", label: "On" },
  { value: "off", label: "Off" },
];

const THEME_NAME = "Theme";
const SCALE_NAME = "Interface scale";
const MOTION_NAME = "Reduce motion";
const FRAME_NAME = "System window frame";

interface AppearanceRowsProps {
  form: SettingsForm;
}

export function AppearanceRows({
  form: { stored, draft },
}: AppearanceRowsProps) {
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const scale = stored.interfaceScale;
  const chooseScale = (interfaceScale: number) => change({ interfaceScale });

  return (
    <>
      <SettingsSection title="Display">
        <SettingRow name={THEME_NAME} hint="Colours of the launcher">
          <Choices
            name={THEME_NAME}
            value={values.theme}
            options={THEMES}
            onChoose={(theme) => change({ theme })}
          />
        </SettingRow>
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
          <Choices
            name={MOTION_NAME}
            value={values.reduceMotion}
            options={MOTION}
            onChoose={(reduceMotion) => change({ reduceMotion })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Window">
        <SettingRow
          name={FRAME_NAME}
          hint="The frame of Windows or Linux instead of the launcher's own bar; Back, Forward and Downloads stay in a row under it"
        >
          <Switch
            checked={values.systemWindowFrame}
            aria-label={FRAME_NAME}
            onCheckedChange={(on) => change({ systemWindowFrame: on })}
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}
