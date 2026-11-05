import { Switch } from "@createrington/ui";
import { CurseforgeKeyRow } from "@/pages/settings/components/CurseforgeKeyRow";
import type {
  SettingsForm,
  SettingsValues,
} from "@/pages/settings/hooks/use-settings-form";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const PRESENCE_NAME = "Rich Presence";
const MODPACK_NAME = "Modpack";
const SERVER_NAME = "Server";

interface IntegrationsRowsProps {
  form: SettingsForm;
}

export function IntegrationsRows({ form }: IntegrationsRowsProps) {
  const { draft } = form;
  const values = draft.values;
  const change = (patch: Partial<SettingsValues>) => draft.change(patch);
  const presence = values?.discordPresence ?? false;

  return (
    <>
      <SettingsSection title="Discord">
        <SettingRow name={PRESENCE_NAME} hint="Shows what you play on Discord">
          <Switch
            checked={presence}
            disabled={!values}
            className="disabled:cursor-default"
            aria-label={PRESENCE_NAME}
            onCheckedChange={(on) => change({ discordPresence: on })}
          />
        </SettingRow>
        <SettingRow name={MODPACK_NAME} hint="The modpack's name and icon">
          <Switch
            checked={values?.discordShowsModpack ?? false}
            disabled={!presence}
            className="disabled:cursor-default"
            aria-label={MODPACK_NAME}
            onCheckedChange={(on) => change({ discordShowsModpack: on })}
          />
        </SettingRow>
        <SettingRow
          name={SERVER_NAME}
          hint="The server the launcher started the game on"
        >
          <Switch
            checked={values?.discordShowsServer ?? false}
            disabled={!presence}
            className="disabled:cursor-default"
            aria-label={SERVER_NAME}
            onCheckedChange={(on) => change({ discordShowsServer: on })}
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="CurseForge">
        <CurseforgeKeyRow form={form} />
      </SettingsSection>
    </>
  );
}
