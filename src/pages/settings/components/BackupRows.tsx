import { Switch } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { OverriddenRow } from "@/pages/settings/components/OverriddenRow";
import { keptLabel } from "@/lib/backups";
import type { Overrides } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { SettingsSection } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

const ROWS = SETTINGS.game;
const ON = "On";
const OFF = "Off";

interface BackupRowsProps {
  form: SettingsForm;
  overrides: Overrides | null;
  onOpenOptions: (instance: string) => void;
}

export function BackupRows({
  form,
  overrides,
  onOpenOptions,
}: BackupRowsProps) {
  const { stored, draft } = form;
  const values = draft.values;
  if (!stored || !values) return null;
  const chooseKept = (count: number) => draft.change({ backupsKept: count });

  return (
    <SettingsSection title="Backups">
      <OverriddenRow
        setting={ROWS.backups}
        owners={
          overrides?.backupsOnExit.map(({ instance, on }) => ({
            instance,
            value: on ? ON : OFF,
          })) ?? null
        }
        onOpenOptions={onOpenOptions}
        control={
          <Switch
            checked={values.backupsOnExit}
            aria-label={ROWS.backups.name}
            onCheckedChange={(on) => draft.change({ backupsOnExit: on })}
          />
        }
      />
      <OverriddenRow
        setting={ROWS.backupsKept}
        owners={
          overrides?.backupsKept.map(({ instance, count }) => ({
            instance,
            value: keptLabel(count),
          })) ?? null
        }
        onOpenOptions={onOpenOptions}
        control={
          <ValueSlider
            label={ROWS.backupsKept.name}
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
