import { Switch } from "@createrington/ui";
import type { OptionsForm } from "@/pages/modpack/options/hooks/use-options-form";
import { OverrideRow } from "@/pages/modpack/options/components/OverrideRow";
import type { AutoBackupSettings } from "@/lib/backups";
import { GAME_SETTINGS } from "@/lib/gameSettings";
import { ValueSlider } from "@/components/ui/value-slider";

const ROWS = GAME_SETTINGS;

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
        name={ROWS.backups.name}
        hint={ROWS.backups.hint}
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
          aria-label={ROWS.backups.name}
          onCheckedChange={(on) => draft.change({ backupsOnExit: on })}
        />
      </OverrideRow>
      <OverrideRow
        name={ROWS.backupsKept.name}
        hint={ROWS.backupsKept.hint}
        own={values.keptOwn}
        disabled={false}
        onChoose={(own) => form.choose("kept", own)}
      >
        <ValueSlider
          label={ROWS.backupsKept.name}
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
