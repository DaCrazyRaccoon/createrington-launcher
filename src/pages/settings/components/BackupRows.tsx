import { Switch } from "@createrington/ui";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { OwnValues } from "@/pages/settings/components/OwnValues";
import { keptLabel } from "@/lib/backups";
import type { Overrides } from "@/lib/settings";
import { SETTINGS } from "@/lib/settingsSearch";
import {
  SettingBlock,
  SettingsSection,
  SettingText,
} from "@/components/ui/setting-rows";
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
      <SettingBlock
        setting={ROWS.backups}
        className="flex min-h-9 items-center justify-between gap-4"
      >
        <div>
          <SettingText setting={ROWS.backups} />
          <OwnValues
            name={ROWS.backups.name}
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
          aria-label={ROWS.backups.name}
          onCheckedChange={(on) => draft.change({ backupsOnExit: on })}
        />
      </SettingBlock>
      <SettingBlock
        setting={ROWS.backupsKept}
        className="flex min-h-9 items-center justify-between gap-4"
      >
        <div>
          <SettingText setting={ROWS.backupsKept} />
          <OwnValues
            name={ROWS.backupsKept.name}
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
          label={ROWS.backupsKept.name}
          value={values.backupsKept}
          min={stored.backupsKept.min}
          max={stored.backupsKept.max}
          step={1}
          show={String}
          onMove={chooseKept}
          onChoose={chooseKept}
        />
      </SettingBlock>
    </SettingsSection>
  );
}
