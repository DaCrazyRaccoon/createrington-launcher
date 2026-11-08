import { useState } from "react";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  Switch,
} from "@createrington/ui";
import { CurseforgeKeyRow } from "@/pages/settings/components/CurseforgeKeyRow";
import type { SettingsForm } from "@/pages/settings/hooks/use-settings-form";
import { SETTINGS } from "@/lib/settingsSearch";
import { AlertDialogContent } from "@/components/ui/dialog";
import { Hint } from "@/components/ui/hint";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.integrations;
const PRESENCE_OFF = "Turn on Rich Presence first";

interface IntegrationsRowsProps {
  form: SettingsForm;
}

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
    <Hint text={PRESENCE_OFF} side="top" when={() => !presence}>
      <span className="inline-flex">
        <Switch
          checked={checked}
          aria-label={label}
          aria-disabled={!presence || undefined}
          className="aria-disabled:cursor-not-allowed aria-disabled:opacity-50"
          onCheckedChange={(on) => {
            if (presence) onChange(on);
          }}
        />
      </span>
    </Hint>
  );
}

export function IntegrationsRows({ form }: IntegrationsRowsProps) {
  const { draft } = form;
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
            aria-label={ROWS.presence.name}
            onCheckedChange={(on) => draft.change({ discordPresence: on })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.modpack}>
          <PresenceSwitch
            presence={presence}
            checked={values?.discordShowsModpack ?? false}
            label={ROWS.modpack.name}
            onChange={(on) => draft.change({ discordShowsModpack: on })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.server}>
          <PresenceSwitch
            presence={presence}
            checked={values?.discordShowsServer ?? false}
            label={ROWS.server.name}
            onChange={(on) =>
              on
                ? setConfirmingServer(true)
                : draft.change({ discordShowsServer: false })
            }
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection>
        <CurseforgeKeyRow form={form} />
      </SettingsSection>
      <AlertDialog open={confirmingServer} onOpenChange={setConfirmingServer}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{ROWS.server.name}?</AlertDialogTitle>
            <AlertDialogDescription>
              The address of every server you join from the launcher goes on
              your Discord profile, where anyone who can see your activity reads
              it. That includes a private server or a friend's home IP.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>Cancel</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => draft.change({ discordShowsServer: true })}
            >
              Confirm
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}
