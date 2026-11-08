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
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const ROWS = SETTINGS.integrations;

interface IntegrationsRowsProps {
  form: SettingsForm;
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
          <Switch
            checked={values?.discordShowsModpack ?? false}
            disabled={!presence}
            className="disabled:cursor-default"
            aria-label={ROWS.modpack.name}
            onCheckedChange={(on) => draft.change({ discordShowsModpack: on })}
          />
        </SettingRow>
        <SettingRow setting={ROWS.server}>
          <Switch
            checked={values?.discordShowsServer ?? false}
            disabled={!presence}
            className="disabled:cursor-default"
            aria-label={ROWS.server.name}
            onCheckedChange={(on) =>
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
