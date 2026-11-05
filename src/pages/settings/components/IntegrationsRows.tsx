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
import { AlertDialogContent } from "@/components/ui/dialog";
import { SettingRow, SettingsSection } from "@/components/ui/setting-rows";

const PRESENCE_NAME = "Rich Presence";
const MODPACK_NAME = "Modpack";
const MODPACK_LABEL = "Show the modpack on Discord";
const SERVER_NAME = "Server";
const SERVER_LABEL = "Show the server on Discord";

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
        <SettingRow name={PRESENCE_NAME} hint="Shows what you play on Discord">
          <Switch
            checked={presence}
            disabled={!values}
            className="disabled:cursor-default"
            aria-label={PRESENCE_NAME}
            onCheckedChange={(on) => draft.change({ discordPresence: on })}
          />
        </SettingRow>
        <SettingRow name={MODPACK_NAME} hint="The modpack's name and icon">
          <Switch
            checked={values?.discordShowsModpack ?? false}
            disabled={!presence}
            className="disabled:cursor-default"
            aria-label={MODPACK_LABEL}
            onCheckedChange={(on) => draft.change({ discordShowsModpack: on })}
          />
        </SettingRow>
        <SettingRow
          name={SERVER_NAME}
          hint="The address of the server the launcher started the game on"
        >
          <Switch
            checked={values?.discordShowsServer ?? false}
            disabled={!presence}
            className="disabled:cursor-default"
            aria-label={SERVER_LABEL}
            onCheckedChange={(on) =>
              on
                ? setConfirmingServer(true)
                : draft.change({ discordShowsServer: false })
            }
          />
        </SettingRow>
      </SettingsSection>
      <SettingsSection title="CurseForge">
        <CurseforgeKeyRow form={form} />
      </SettingsSection>
      <AlertDialog open={confirmingServer} onOpenChange={setConfirmingServer}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{SERVER_LABEL}?</AlertDialogTitle>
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
