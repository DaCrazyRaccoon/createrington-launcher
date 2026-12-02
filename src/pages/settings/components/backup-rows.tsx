import { Switch } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { t } from "@lingui/core/macro";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { OverriddenRow } from "@/pages/settings/components/overridden-row";
import { keptLabel } from "@/lib/backups";
import { ownersOf, switchText } from "@/lib/settings";
import { SETTINGS } from "@/lib/settings-search";
import { SettingsSection } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const ROWS = SETTINGS.game;

export function BackupRows() {
  const { form, overrides } = useSettings();
  const { stored, draft } = form;
  const values = draft.values;
  if (!stored || !values) return null;
  const chooseKept = (count: number) => draft.change({ backupsKept: count });

  return (
    <SettingsSection title={t`Backups`}>
      <OverriddenRow
        setting={ROWS.backups}
        owners={ownersOf(overrides?.backupsOnExit, switchText)}
        control={
          <Switch
            checked={values.backupsOnExit}
            aria-label={i18n._(ROWS.backups.name)}
            onCheckedChange={(on) => draft.change({ backupsOnExit: on })}
          />
        }
      />
      <OverriddenRow
        setting={ROWS.backupsKept}
        owners={ownersOf(overrides?.backupsKept, keptLabel)}
        control={
          <ValueSlider
            label={i18n._(ROWS.backupsKept.name)}
            value={values.backupsKept}
            min={stored.backupsKept.min}
            max={stored.backupsKept.max}
            step={1}
            show={String}
            onMove={chooseKept}
            onChoose={chooseKept}
          />
        }
      />
    </SettingsSection>
  );
}
