import { Switch } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { OwnValues } from "@/pages/settings/components/OwnValues";
import {
  BACKUPS_HINT,
  BACKUPS_NAME,
  KEPT_HINT,
  KEPT_NAME,
  keptLabel,
} from "@/lib/backups";
import type { Overrides } from "@/lib/settings";
import { SettingsSection, SettingText } from "@/components/ui/setting-rows";
import { ValueSlider } from "@/components/ui/value-slider";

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
      <div className="flex min-h-9 items-center justify-between gap-4">
        <div>
          <SettingText name={BACKUPS_NAME} hint={BACKUPS_HINT} />
          <OwnValues
            name={BACKUPS_NAME}
            owners={
              overrides?.backupsOnExit.map(({ instance, on }) => ({
                instance,
                value: on ? ON : OFF,
              })) ?? null
            }
            onOpen={onOpenOptions}
          />
        </div>
        <Switch
          checked={values.backupsOnExit}
          aria-label={BACKUPS_NAME}
          onCheckedChange={(on) => draft.change({ backupsOnExit: on })}
        />
      </div>
      <div className="flex min-h-9 items-center justify-between gap-4">
        <div>
          <SettingText name={KEPT_NAME} hint={KEPT_HINT} />
          <OwnValues
            name={KEPT_NAME}
            owners={
              overrides?.backupsKept.map(({ instance, count }) => ({
                instance,
                value: keptLabel(count),
              })) ?? null
            }
            onOpen={onOpenOptions}
          />
        </div>
        <ValueSlider
          label={KEPT_NAME}
          value={values.backupsKept}
          min={stored.backupsKept.min}
          max={stored.backupsKept.max}
          step={1}
          show={String}
          onMove={chooseKept}
          onChoose={chooseKept}
        />
      </div>
    </SettingsSection>
  );
}
