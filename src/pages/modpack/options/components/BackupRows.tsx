import { Switch } from "@createrington/ui";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import {
  BACKUPS_HINT,
  BACKUPS_NAME,
  KEPT_HINT,
  KEPT_NAME,
  type AutoBackupSettings,
} from "@/lib/backups";
import { ValueSlider } from "@/components/ui/value-slider";

interface BackupRowsProps {
  settings: AutoBackupSettings;
  form: OptionsForm;
}

export function BackupRows({ settings, form }: BackupRowsProps) {
  const { draft } = form;
  const values = draft.values;
  if (!values) return null;
  const chooseKept = (count: number) => draft.change({ backupsKept: count });

  return (
    <>
      <OverrideRow
        name={BACKUPS_NAME}
        hint={BACKUPS_HINT}
        own={values.backupsOwn}
        disabled={false}
        onChoose={(own) => form.choose("backups", own)}
      >
        <Switch
          checked={
            values.backupsOwn ? values.backupsOnExit : settings.launcherOn
          }
          disabled={!values.backupsOwn}
          className="disabled:cursor-default"
          aria-label={BACKUPS_NAME}
          onCheckedChange={(on) => draft.change({ backupsOnExit: on })}
        />
      </OverrideRow>
      <OverrideRow
        name={KEPT_NAME}
        hint={KEPT_HINT}
        own={values.keptOwn}
        disabled={false}
        onChoose={(own) => form.choose("kept", own)}
      >
        <ValueSlider
          label={KEPT_NAME}
          value={
            values.keptOwn ? values.backupsKept : settings.launcherKept.count
          }
          min={settings.launcherKept.min}
          max={settings.launcherKept.max}
          step={1}
          show={String}
          disabled={!values.keptOwn}
          onMove={chooseKept}
          onChoose={chooseKept}
        />
      </OverrideRow>
    </>
  );
}
