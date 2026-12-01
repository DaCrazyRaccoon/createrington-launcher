import { useState } from "react";
import { Switch } from "@createrington/ui";
import { i18n } from "@lingui/core";
import { CurseforgeKeyRow } from "@/pages/settings/components/CurseforgeKeyRow";
import { useSettings } from "@/pages/settings/hooks/use-settings";
import { SETTINGS } from "@/lib/settingsSearch";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Blocked } from "@/components/ui/blocked";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.integrations;
const PRESENCE_OFF = "Turn on Rich Presence first";

interface PresenceSwitchProps {
  presence: boolean;
  checked: boolean;
  label: string;
  onChange: (on: boolean) => void;
}

function PresenceSwitch({
  presence,
  checked,
  label,
  onChange,
}: PresenceSwitchProps) {
  return (
    <Blocked reason={presence ? null : PRESENCE_OFF} wrapped>
      <Switch checked={checked} aria-label={label} onCheckedChange={onChange} />
    </Blocked>
  );
}

export function IntegrationsRows() {
  const { draft } = useSettings().form;
  const values = draft.values;
  const presence = values?.discordPresence ?? false;
  const [confirmingServer, setConfirmingServer] = useState(false);

  return (
    <>
      <SettingsSection title="Discord">
        <SettingRow setting={ROWS.presence}>
          <Switch
            checked={presence}
            disabled={!values}
            className="disabled:cursor-default"
            aria-label={i18n._(ROWS.presence.name)}
            onCheckedChange={(on) => draft.change({ discordPresence: on })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.modpack}>
          <PresenceSwitch
            presence={presence}
            checked={values?.discordShowsModpack ?? false}
            label={i18n._(ROWS.modpack.name)}
            onChange={(on) => draft.change({ discordShowsModpack: on })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.server}>
          <PresenceSwitch
            presence={presence}
            checked={values?.discordShowsServer ?? false}
            label={i18n._(ROWS.server.name)}
            onChange={(on) =>
              on
                ? setConfirmingServer(true)
                : draft.change({ discordShowsServer: false })
            }
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection>
        <CurseforgeKeyRow />
      </SettingsSection>
      <ConfirmDialog
        open={confirmingServer}
        title={`${i18n._(ROWS.server.name)}?`}
        description="The address of every server you join from the launcher is visible to anyone who can see your Discord activity. That includes private servers and home IPs."
        confirmLabel="Show"
        onClose={() => setConfirmingServer(false)}
        onConfirm={() => draft.change({ discordShowsServer: true })}
      />
    </>
  );
}
