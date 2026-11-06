import { Switch } from "@createrington/ui";
import type { ReduceMotion } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { Choices } from "@/pages/settings/components/Choices";
import { ThemeCards } from "@/pages/settings/components/ThemeCards";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const ROWS = SETTINGS.appearance;

const MOTION: { value: ReduceMotion; label: string }[] = [
  { value: "system", label: "System" },
  { value: "on", label: "On" },
  { value: "off", label: "Off" },
];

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
        <SettingRow setting={ROWS.theme} stacked>
          <ThemeCards
            name={ROWS.theme.name}
            value={values.theme}
            onChoose={(theme) => change({ theme })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.scale}>
          <ValueSlider
            label={ROWS.scale.name}
            value={values.interfaceScale}
            min={scale.min}
            max={scale.max}
            step={scale.step}
            show={(percent) => `${percent}%`}
            onMove={chooseScale}
            onChoose={chooseScale}
          />
        </SettingRow>
        <SettingRow setting={ROWS.motion}>
          <Choices
            name={ROWS.motion.name}
            value={values.reduceMotion}
            options={MOTION}
            onChoose={(reduceMotion) => change({ reduceMotion })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="Window">
        <SettingRow setting={ROWS.frame}>
          <Switch
            checked={values.systemWindowFrame}
            aria-label={ROWS.frame.name}
            onCheckedChange={(on) => change({ systemWindowFrame: on })}
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}
