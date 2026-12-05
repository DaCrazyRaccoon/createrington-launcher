import {
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
  Switch,
} from "@createrington/ui";
import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg, t } from "@lingui/core/macro";
import { ExternalLink, Languages } from "lucide-react";
import { percentLabel } from "@/lib/format";
import { LANGUAGES, languageShown } from "@/lib/language";
import { languageLabel, TRANSLATIONS_PAGE } from "@/lib/languages";
import type { ReduceMotion } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { Choices } from "@/pages/settings/components/choices";
import { ThemeCards } from "@/pages/settings/components/theme-cards";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import type { SettingsValues } from "@/lib/settings-form";
import { openPage } from "@/components/open-page";
import { showFailure } from "@/components/toasts/show";
import { enterTranslateMode } from "@/lib/translate-mode";
import {
  SettingAction,
  SettingRow,
  SettingsSection,
} from "@/components/ui/setting-rows";
import { Select } from "@/components/ui/select";
import { ValueSlider } from "@/components/ui/value-slider";

const ROWS = SETTINGS.appearance;
const PERCENT = 100;

const MOTION: { value: ReduceMotion; label: MessageDescriptor }[] = [
  {
    value: "system",
    label: msg({
      message: "System",
      context: "Reduce motion",
      comment: "Reduce motion follows the system setting",
    }),
  },
  {
    value: "on",
    label: msg({
      message: "On",
      context: "Reduce motion",
      comment: "Reduce motion is on",
    }),
  },
  {
    value: "off",
    label: msg({
      message: "Off",
      context: "Reduce motion",
      comment: "Reduce motion is off",
    }),
  },
];

export function AppearanceRows() {
  const { stored, draft } = useSettings().form;
  const values = draft.values;
  if (!stored || !values) return null;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const scale = stored.interfaceScale;
  const chooseScale = (interfaceScale: number) => change({ interfaceScale });

  return (
    <>
      <SettingsSection>
        <SettingRow setting={ROWS.theme} stacked>
          <ThemeCards
            name={i18n._(ROWS.theme.name)}
            value={values.theme}
            onChoose={(theme) => change({ theme })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.language}>
          <Select
            value={languageShown(values.language)}
            onValueChange={(language) => change({ language })}
          >
            <SelectTrigger
              size="sm"
              aria-label={i18n._(ROWS.language.name)}
              className="w-44"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {LANGUAGES.map((language) => (
                <SelectItem key={language} value={language} lang={language}>
                  {languageLabel(language)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </SettingRow>
        <SettingRow setting={ROWS.translate}>
          <div className="flex shrink-0 gap-2">
            {__TRANSLATE__ && (
              <SettingAction
                label={t`Translate in a window next to the launcher`}
                onClick={() => enterTranslateMode().catch(showFailure)}
              >
                <Languages />
              </SettingAction>
            )}
            <SettingAction
              label={t`Open the translations on GitHub`}
              onClick={() => openPage(TRANSLATIONS_PAGE)}
            >
              <ExternalLink />
            </SettingAction>
          </div>
        </SettingRow>
        <SettingRow setting={ROWS.scale}>
          <ValueSlider
            label={i18n._(ROWS.scale.name)}
            value={values.interfaceScale}
            min={scale.min}
            max={scale.max}
            step={scale.step}
            show={(percent) => percentLabel(percent / PERCENT)}
            onMove={chooseScale}
            onChoose={chooseScale}
          />
        </SettingRow>
        <SettingRow setting={ROWS.motion}>
          <Choices
            name={i18n._(ROWS.motion.name)}
            value={values.reduceMotion}
            options={MOTION.map(({ value, label }) => ({
              value,
              label: i18n._(label),
            }))}
            onChoose={(reduceMotion) => change({ reduceMotion })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.frame}>
          <Switch
            checked={values.systemWindowFrame}
            aria-label={i18n._(ROWS.frame.name)}
            onCheckedChange={(on) => change({ systemWindowFrame: on })}
          />
        </SettingRow>
      </SettingsSection>
    </>
  );
}
